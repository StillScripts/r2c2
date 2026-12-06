//! Publish, rollback and unpublish (spec 8.2–8.3): each moves a page's live pointer in one
//! transaction, with a release recording who did it and where the page was served.

use std::sync::LazyLock;

use laravel::db::{self, Json};
use laravel::model::create;
use laravel::storage;

use crate::config::services::Turnstile;
use crate::html::{ASSETS_PREFIX, FormDefinition, NodePipeline, Problem, ReleaseOptions, build_release, hash_content};
use crate::models::{Domain, Form, Page, PageVersion, Release, Site, Stylesheet, Theme, User};

/// The shared custom elements published pages load (`packages/elements`, ADR-012).
const ELEMENTS_JS: &str = include_str!("../resources/elements/site-elements.js");
static ELEMENTS_HASH: LazyLock<String> = LazyLock::new(|| hash_content(ELEMENTS_JS));

/// What the edge Worker reads, as `packages/core/src/keys.ts` lays it out.
const EDGE: &str = "edge";

/// Why a page's live version didn't change.
#[derive(Debug, PartialEq)]
pub enum PublishError {
    /// The draft broke the house rules: every problem, warnings included, in line order.
    Problems(Vec<Problem>),
    /// Another live page, at `path`, declares a form called `form` with different fields.
    FormClash { form: String, path: String },
    /// The page has no version to roll back to.
    NoVersion,
    /// The version asked for is already live.
    AlreadyLive,
    /// The page isn't published, so there's nothing to take offline.
    NotLive,
}

/// A published page's version, and what the checks would like changed without requiring it.
pub struct Published {
    pub version: PageVersion,
    pub warnings: Vec<Problem>,
}

/// Puts `page`'s draft live at its path (spec 8.2). An unchanged draft and theme reuse the live
/// version and still record a release.
pub async fn publish(
    site: &Site,
    page: &mut Page,
    user: &User,
    node: &impl NodePipeline,
) -> laravel::Result<Result<Published, PublishError>> {
    let canonical_url = match site.primary_domain_id {
        Some(id) => Domain::find(id)
            .await?
            .map(|domain| format!("https://{}{}", domain.hostname, page.path)),
        None => None,
    };
    let sitekey = laravel::config().section::<Turnstile>().site_key.clone();
    let elements_url = format!("/_elements/{}.js", *ELEMENTS_HASH);
    let options = ReleaseOptions {
        theme_css: &site.draft_css,
        canonical_url: canonical_url.as_deref(),
        sitekey: sitekey.as_deref(),
        elements_url: &elements_url,
        css_url: &|hash| format!("{ASSETS_PREFIX}{hash}.css"),
    };

    let release = match build_release(&page.draft_html, &options, node).await? {
        Ok(release) => release,
        Err(problems) => return Ok(Err(PublishError::Problems(problems))),
    };
    if release.draft_with_ids != page.draft_html {
        return Err(laravel::Error::msg(
            "a saved draft lacks element ids; publishing it would hash differently each time",
        ));
    }
    if let Some(clash) = form_clash(page, &release.outline.forms).await? {
        return Ok(Err(clash));
    }

    let edge = storage::disk(EDGE)?;
    let elements = async {
        if release.uses_elements {
            edge.put(&elements_key(), ELEMENTS_JS).await?;
        }
        laravel::Result::Ok(())
    };
    let (version_key, css_key) = (
        version_key(site.id, &release.hash),
        asset_key(site.id, &release.css_hash, "css"),
    );
    tokio::try_join!(
        edge.put(&version_key, release.html.as_str()),
        edge.put(&css_key, release.css.as_str()),
        elements,
    )?;

    let outline = &release.outline;
    let (version, live) = db::transaction_with_attempts(3, async |_| {
        let theme = Theme::snapshot(site.id, &site.draft_css).await?;
        let stylesheet = Stylesheet::snapshot(&theme, &release.css).await?;
        let version = PageVersion::first_or_create(
            PageVersion::page_id.eq(page.id) & PageVersion::hash.eq(&release.hash),
            create!(PageVersion {
                theme_id: theme.id,
                stylesheet_id: stylesheet.id,
                user_id: Some(user.id),
                html: &release.html,
                title: &outline.title,
                description: outline.description.clone(),
                forms: Json(outline.forms.clone()),
                ..
            }),
        )
        .await?;
        let live = go_live(page, Some(&version), user).await?;
        Ok((version, live))
    })
    .await?;

    *page = live;
    Ok(Ok(Published {
        version,
        warnings: release.warnings,
    }))
}

/// Puts an earlier version of `page` live again, at the page's current path (spec 8.3): the one
/// with `hash`, or else the last one live before the current one. No compile: the version holds
/// its HTML and stylesheet.
pub async fn rollback(
    page: &mut Page,
    hash: Option<&str>,
    user: &User,
) -> laravel::Result<Result<PageVersion, PublishError>> {
    let target = match hash {
        Some(hash) => PageVersion::first_where(PageVersion::page_id.eq(page.id) & PageVersion::hash.eq(hash)).await?,
        None => previous_version(page).await?,
    };
    let Some(version) = target else {
        return Ok(Err(PublishError::NoVersion));
    };
    if page.live_version_id == Some(version.id) {
        return Ok(Err(PublishError::AlreadyLive));
    }
    if let Some(clash) = form_clash(page, &version.forms).await? {
        return Ok(Err(clash));
    }

    *page = db::transaction_with_attempts(3, async |_| go_live(page, Some(&version), user).await).await?;

    Ok(Ok(version))
}

/// Takes `page` offline (spec 8.3), retiring the forms no other live page declares.
pub async fn unpublish(page: &mut Page, user: &User) -> laravel::Result<Result<(), PublishError>> {
    if page.live_version_id.is_none() {
        return Ok(Err(PublishError::NotLive));
    }

    *page = db::transaction_with_attempts(3, async |_| go_live(page, None, user).await).await?;

    Ok(Ok(()))
}

/// Where the edge keeps a version's HTML.
pub fn version_key(site_id: u64, hash: &str) -> String {
    format!("sites/{site_id}/versions/{hash}.html")
}

/// Where the edge keeps a site's asset, such as a page's CSS.
pub fn asset_key(site_id: u64, hash: &str, extension: &str) -> String {
    format!("sites/{site_id}/assets/{hash}.{extension}")
}

/// Where the edge keeps the shared elements script.
pub fn elements_key() -> String {
    format!("shared/elements/{}.js", *ELEMENTS_HASH)
}

/// The newest version in the page's releases that isn't the live one.
async fn previous_version(page: &Page) -> laravel::Result<Option<PageVersion>> {
    let mut earlier = Release::page_id.eq(page.id) & Release::page_version_id.is_not_null();
    if let Some(live) = page.live_version_id {
        earlier &= Release::page_version_id.ne(live);
    }
    let release = Release::query()
        .filter(earlier)
        .order_by(Release::id.desc())
        .first()
        .await?;

    match release.and_then(|release| release.page_version_id) {
        Some(id) => PageVersion::find(id).await,
        None => Ok(None),
    }
}

/// A form of `forms` that another live page declares with different fields (ADR-029).
async fn form_clash(page: &Page, forms: &[FormDefinition]) -> laravel::Result<Option<PublishError>> {
    for definition in forms {
        let Some(form) = Form::first_where(Form::site_id.eq(page.site_id) & Form::name.eq(&definition.name)).await?
        else {
            continue;
        };
        if form.fields.0 == definition.fields {
            continue;
        }
        let other = form.pages().query().filter(Page::id.ne(page.id)).first().await?;
        if let Some(other) = other {
            return Ok(Some(PublishError::FormClash {
                form: definition.name.clone(),
                path: other.served_path().to_owned(),
            }));
        }
    }

    Ok(None)
}

/// Moves `page`'s live pointer to `version`, or takes it offline, inside the caller's transaction:
/// the release, the pointer, the forms registry and the site's revision, together. Returns the
/// page as it now is.
async fn go_live(page: &Page, version: Option<&PageVersion>, user: &User) -> laravel::Result<Page> {
    let path = match version {
        Some(_) => page.path.as_str(),
        None => page.served_path(),
    };
    create!(Release {
        page_id: page.id,
        page_version_id: version.map(|version| version.id),
        user_id: Some(user.id),
        path: path,
    })
    .await?;

    let mut page = page.clone();
    page.set_live_version(version).await?;

    let forms = version.map(|version| version.forms.0.as_slice()).unwrap_or_default();
    let mut declared = Vec::with_capacity(forms.len());
    for definition in forms {
        let form = Form::update_or_create(
            Form::site_id.eq(page.site_id) & Form::name.eq(&definition.name),
            create!(Form {
                fields: Json(definition.fields.clone()),
                ..
            }),
        )
        .await?;
        declared.push(form.id);
    }
    page.forms().sync(declared).await?;

    Site::query()
        .filter(Site::id.eq(page.site_id))
        .increment(Site::revision, 1)
        .await?;

    Ok(page)
}
