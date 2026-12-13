//! Publish, rollback and unpublish (spec 8.2–8.3): each moves a page's live pointer in one
//! transaction, with a release recording who did it and where the page was served. The site's
//! sync then pushes the change to the edge (ADR-038). A preview renders the draft as publish
//! would and writes it straight to the edge, touching nothing in the database (ADR-042).

use std::collections::HashSet;

use laravel::db::{self, Json};
use laravel::model::create;

use crate::config::services::Turnstile;
use crate::edge::{
    CSS, DRAFTS_PREFIX, ELEMENTS_HASH, ELEMENTS_JS, ELEMENTS_PREFIX, Edge, HTML, JS, Put, asset_key, draft_key,
    elements_key, put_all,
};
use crate::html::{
    ASSETS_PREFIX, FormDefinition, Pipeline, Problem, ProblemKind, Release as Rendered, ReleaseOptions, build_release,
    media_urls,
};
use crate::models::{Form, Media, Page, PageVersion, Release, Site, Stylesheet, Theme, User};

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

impl std::fmt::Display for PublishError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Problems(problems) => Problem::write_errors(f, problems),
            Self::FormClash { form, path } => write!(
                f,
                "the live page at {path} has a form called `{form}` with different fields."
            ),
            Self::NoVersion => f.write_str("there's no such version of the page."),
            Self::AlreadyLive => f.write_str("that version is already live."),
            Self::NotLive => f.write_str("the page isn't published."),
        }
    }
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
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Published, PublishError>> {
    let canonical_url = site
        .primary_hostname()
        .await?
        .map(|hostname| format!("https://{hostname}{}", page.path));
    let release = match render(site, page, canonical_url.as_deref(), pipeline).await? {
        Ok(release) => release,
        Err(problems) => return Ok(Err(PublishError::Problems(problems))),
    };
    if let Some(clash) = form_clash(page, &release.outline.forms).await? {
        return Ok(Err(clash));
    }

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

/// A draft's preview link, and what the checks would like changed without requiring it.
pub struct Preview {
    pub url: String,
    pub hash: String,
    pub warnings: Vec<Problem>,
}

/// Renders `page`'s draft as publish would, without a canonical link, and writes it to the edge
/// at `/_drafts/<slug>/<hash>`, where anyone with the link can see it (ADR-042). Files go first,
/// so the page never loads before its CSS. Without edge settings nothing is written, but the link
/// is still returned.
pub async fn preview(
    site: &Site,
    page: &Page,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Preview, Vec<Problem>>> {
    let release = match render(site, page, None, pipeline).await? {
        Ok(release) => release,
        Err(problems) => return Ok(Err(problems)),
    };

    match Edge::configured() {
        Some(edge) => {
            let mut files = vec![Put::file(
                asset_key(site.id, &release.css_hash, "css"),
                &release.css,
                CSS,
            )];
            if release.uses_elements {
                files.push(Put::file(elements_key(), ELEMENTS_JS, JS));
            }
            put_all(&edge, &files).await?;
            let draft = Put::file(draft_key(site.id, &page.slug, &release.hash), &release.html, HTML);
            put_all(&edge, &[draft]).await?;
        }
        None => tracing::info!(
            site = site.id,
            "skipping the preview upload: the Cloudflare settings aren't set"
        ),
    }

    Ok(Ok(Preview {
        url: format!(
            "https://{}{DRAFTS_PREFIX}{}/{}",
            site.served_hostname().await?,
            page.slug,
            release.hash
        ),
        hash: release.hash,
        warnings: release.warnings,
    }))
}

/// Renders `page`'s draft with the site's theme, as publish and preview serve it.
async fn render(
    site: &Site,
    page: &Page,
    canonical_url: Option<&str>,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Rendered, Vec<Problem>>> {
    let sitekey = laravel::config().section::<Turnstile>().site_key.clone();
    let elements_url = format!("{ELEMENTS_PREFIX}{}.js", *ELEMENTS_HASH);
    let options = ReleaseOptions {
        theme_css: &site.draft_css,
        canonical_url,
        sitekey: sitekey.as_deref(),
        elements_url: &elements_url,
        css_url: &|hash| format!("{ASSETS_PREFIX}{hash}.css"),
    };

    let missing = missing_media(site, &page.draft_html).await?;
    if !missing.is_empty() {
        return Ok(Err(missing));
    }
    let release = match build_release(&page.draft_html, &options, pipeline).await? {
        Ok(release) => release,
        Err(problems) => return Ok(Err(problems)),
    };
    if release.draft_with_ids != page.draft_html {
        return Err(laravel::Error::msg(
            "a saved draft lacks element ids; rendering it would hash differently each time",
        ));
    }
    Ok(Ok(release))
}

/// The page's `/assets/` images that the site's media library doesn't hold, so a mistyped hash
/// can't go live as a broken image (ADR-043).
async fn missing_media(site: &Site, html: &str) -> laravel::Result<Vec<Problem>> {
    let urls = media_urls(html);
    if urls.is_empty() {
        return Ok(Vec::new());
    }
    let held: HashSet<String> = Media::query()
        .filter(Media::site_id.eq(site.id))
        .get()
        .await?
        .iter()
        .map(Media::url)
        .collect();

    Ok(urls
        .into_iter()
        .filter(|(_, url)| !held.contains(url))
        .map(|(line, url)| Problem {
            line,
            kind: ProblemKind::UnknownMedia { url },
        })
        .collect())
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

    Site::touch(page.site_id).await?;

    Ok(page)
}
