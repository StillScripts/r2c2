//! Publish, rollback and unpublish (spec 8.2–8.3): each moves a page's live pointer in one
//! transaction, with a release recording who did it and where the page was served. The site's
//! sync then pushes the change to the edge (ADR-038). A preview renders the draft as publish
//! would and writes it straight to the edge, touching nothing in the database (ADR-042). Publishing
//! a shared part rebuilds every live page that uses it, together (ADR-047).

use std::collections::{BTreeSet, HashMap, HashSet};
use std::time::Instant;

use futures::{StreamExt, TryStreamExt, stream};
use laravel::db::{self, Json};
use laravel::model::{create, update};

use crate::config::services::Turnstile;
use crate::edge::{
    CSS, DRAFTS_PREFIX, ELEMENTS_HASH, ELEMENTS_JS, ELEMENTS_PREFIX, Edge, HTML, JS, Put, asset_key, draft_key,
    elements_key, put_all,
};
use crate::html::{
    ASSETS_PREFIX, FormDefinition, Parts, Pipeline, Problem, ProblemKind, Release as Rendered, ReleaseOptions,
    build_release, hash_content, media_urls, part_names,
};
use crate::models::{
    Form, Media, Page, PageVersion, Part, PartRelease, PartUse, Release, Site, Stylesheet, Theme, User, live_source,
};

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
    /// Other changes to the site kept going live while this one rendered.
    Busy,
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
            Self::Busy => f.write_str("the site kept changing while this was being published."),
        }
    }
}

/// A published page's version, and what the checks would like changed without requiring it.
pub struct Published {
    pub version: PageVersion,
    pub warnings: Vec<Problem>,
}

/// How many times to render for a site that keeps changing meanwhile.
const ATTEMPTS: usize = 3;

/// How many pages to render at once when a part changes. Each is a few calls to the pipeline.
const CONCURRENT_RENDERS: usize = 8;

/// Puts `page`'s draft live at its path (spec 8.2). An unchanged draft and theme reuse the live
/// version and still record a release.
pub async fn publish(
    site: &Site,
    page: &mut Page,
    user: &User,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Published, PublishError>> {
    let html = page.draft_html.clone();
    publish_html(site, page, &html, user, pipeline).await
}

/// Puts `html`, a draft of `page` with its element ids, live at the page's path. A page that uses
/// parts is rendered again when something else on the site went live meanwhile, so it can't bring
/// back an old part.
async fn publish_html(
    site: &Site,
    page: &mut Page,
    html: &str,
    user: &User,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Published, PublishError>> {
    let names = part_names(html)?;
    for _ in 0..ATTEMPTS {
        let revision = Site::find_or_fail(site.id).await?.revision;
        let (parts, new_parts) = live_parts(site.id, &names).await?;
        let rendering = Rendering::new(site, &parts, primary_origin(site).await?);
        let release = match rendering.release(html, &page.path, pipeline).await? {
            Ok(release) => release,
            Err(problems) => return Ok(Err(PublishError::Problems(problems))),
        };
        if let Some(clash) = form_clash(site.id, &[page.id], &release.outline.forms).await? {
            return Ok(Err(clash));
        }

        let published = db::transaction_with_attempts(3, async |_| {
            if names.is_empty() {
                Site::touch(site.id).await?;
            } else if !Site::touch_since(site.id, revision).await? {
                return Ok(None);
            }
            for part in &new_parts {
                part.clone().go_live(&part.draft_html, user).await?;
            }
            let theme = Theme::snapshot(site.id, &site.draft_css).await?;
            let version = save_version(page.id, &theme, html, &names, &release, user).await?;
            let live = go_live(page, Some(&version), &page.path, None, user).await?;
            Ok(Some((version, live)))
        })
        .await?;

        if let Some((version, live)) = published {
            *page = live;
            return Ok(Ok(Published {
                version,
                warnings: release.warnings,
            }));
        }
    }
    Ok(Err(PublishError::Busy))
}

/// What fills a page of site `site_id` that's going live: each part's live version, or the draft
/// of a part that has never been live. Returns those of `names` that would go live for the first
/// time too.
async fn live_parts(site_id: u64, names: &[String]) -> laravel::Result<(Parts, Vec<Part>)> {
    let parts = Part::all_with_live(site_id).await?;
    let html = parts
        .iter()
        .map(|part| {
            let html = part.live_version.as_ref().map_or(&part.draft_html, |live| &live.html);
            (part.name.clone(), html.clone())
        })
        .collect();
    let new = parts
        .into_iter()
        .filter(|part| part.live_version_id.is_none() && names.contains(&part.name))
        .collect();
    Ok((html, new))
}

/// Saves what was rendered from `source` as a version of the page. Identical HTML reuses its
/// version, which may have been rendered from a different source: a header moved into a part word
/// for word gives the same page, but has to follow the part from then on.
async fn save_version(
    page_id: u64,
    theme: &Theme,
    source: &str,
    parts: &[String],
    release: &Rendered,
    user: &User,
) -> laravel::Result<PageVersion> {
    let source_html = (!parts.is_empty()).then(|| source.to_owned());
    let stylesheet = Stylesheet::snapshot(theme, &release.css).await?;
    let mut version = PageVersion::first_or_create(
        PageVersion::page_id.eq(page_id) & PageVersion::hash.eq(&release.hash),
        create!(PageVersion {
            theme_id: theme.id,
            stylesheet_id: stylesheet.id,
            user_id: Some(user.id),
            html: &release.html,
            source_html: source_html.clone(),
            title: &release.outline.title,
            description: release.outline.description.clone(),
            forms: Json(release.outline.forms.clone()),
            ..
        }),
    )
    .await?;
    if version.source_html != source_html {
        update!(version {
            source_html: source_html
        })
        .await?;
    }
    Ok(version)
}

/// Why a part's live version didn't change.
#[derive(Debug, PartialEq)]
pub enum PartError {
    /// Live pages that couldn't be rebuilt with it, by path. Nothing changed on any page.
    Pages(Vec<(String, PublishError)>),
    /// The part has no version to roll back to.
    NoVersion,
    /// The draft, or the version asked for, is already live.
    AlreadyLive,
    /// Other changes to the site kept going live while this one rendered.
    Busy,
}

/// A part that has gone live, and the pages rebuilt with it.
pub struct PublishedPart {
    pub part: Part,
    pub version: String,
    /// Each page's path and what the checks would like changed on it.
    pub pages: Vec<(String, Vec<Problem>)>,
}

/// Puts `part`'s draft live on every live page that uses it, or changes nothing (ADR-047).
pub async fn publish_part(
    part: &Part,
    user: &User,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<PublishedPart, PartError>> {
    put_part_live(part, &part.draft_html, user, pipeline).await
}

/// Puts an earlier version of `part` live again, as `publish_part` does its draft: the one with
/// `hash`, or else the last one live before the current one. The draft stays.
pub async fn rollback_part(
    part: &Part,
    hash: Option<&str>,
    user: &User,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<PublishedPart, PartError>> {
    match part.earlier_version(hash).await? {
        Some(version) => put_part_live(part, &version.html, user, pipeline).await,
        None => Ok(Err(PartError::NoVersion)),
    }
}

/// Rebuilds every live page that uses `part` with `html` in its place, from what each page was
/// last published from, so unpublished edits and moves stay unpublished. Then puts them all live
/// in one transaction with one sync.
async fn put_part_live(
    part: &Part,
    html: &str,
    user: &User,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<PublishedPart, PartError>> {
    for _ in 0..ATTEMPTS {
        let started = Instant::now();
        let site = Site::find_or_fail(part.site_id).await?;
        let mut part = Part::find_or_fail(part.id).await?;
        part.load(Part::live_version).await?;
        if part.live_version.as_ref().is_some_and(|live| live.html == html) {
            return Ok(Err(PartError::AlreadyLive));
        }

        let uses = PartUse::on(site.id).await?;
        let pages: Vec<(&Page, &str)> = uses
            .live_pages(&part.name)
            .filter_map(|page| Some((page, live_source(page)?)))
            .collect();
        let (mut parts, _) = live_parts(site.id, &[]).await?;
        parts.insert(&part.name, html);
        let rendering = Rendering::new(&site, &parts, primary_origin(&site).await?);
        // A closure passed to `map` would make this future's `Send` too general to prove.
        let mut renders = Vec::with_capacity(pages.len());
        for (page, source) in &pages {
            renders.push(rendering.release(source, page.served_path(), pipeline));
        }
        let rendered: Vec<_> = stream::iter(renders).buffered(CONCURRENT_RENDERS).try_collect().await?;

        let mut releases = Vec::new();
        let mut refused = Vec::new();
        for ((page, _), release) in pages.iter().zip(rendered) {
            match release {
                Ok(release) => releases.push(release),
                Err(problems) => refused.push((page.served_path().to_owned(), PublishError::Problems(problems))),
            }
        }
        if refused.is_empty() {
            refused = batch_form_clashes(site.id, &pages, &releases).await?;
        }
        if !refused.is_empty() {
            return Ok(Err(PartError::Pages(refused)));
        }
        tracing::info!(
            site = site.id,
            part = part.name,
            pages = pages.len(),
            milliseconds = started.elapsed().as_millis() as u64,
            "rendered the pages that use a part"
        );

        let published = db::transaction_with_attempts(3, async |_| {
            if !Site::touch_since(site.id, site.revision).await? {
                return Ok(None);
            }
            let mut part = part.clone();
            let part_release = part.go_live(html, user).await?;
            let theme = Theme::snapshot(site.id, &site.draft_css).await?;
            for ((page, source), release) in pages.iter().zip(&releases) {
                let names = part_names(source)?;
                let version = save_version(page.id, &theme, source, &names, release, user).await?;
                go_live(page, Some(&version), page.served_path(), Some(&part_release), user).await?;
            }
            Ok(Some(part))
        })
        .await?;

        if let Some(mut part) = published {
            part.load(Part::live_version).await?;
            return Ok(Ok(PublishedPart {
                part,
                version: hash_content(html),
                pages: pages
                    .iter()
                    .zip(releases)
                    .map(|((page, _), release)| (page.served_path().to_owned(), release.warnings))
                    .collect(),
            }));
        }
    }
    Ok(Err(PartError::Busy))
}

/// Deletes `part`, unless a page's draft or live version uses it: then gives their paths.
pub async fn delete_part(part: &Part) -> laravel::Result<Result<(), Vec<String>>> {
    db::transaction_with_attempts(3, async |_| {
        let uses = PartUse::on(part.site_id).await?;
        let paths: BTreeSet<String> = uses
            .live_pages(&part.name)
            .map(|page| page.served_path().to_owned())
            .chain(uses.draft_pages(&part.name).map(|page| page.path.clone()))
            .collect();
        if paths.is_empty() {
            Site::touch(part.site_id).await?;
            part.clone().delete().await?;
            Ok(Ok(()))
        } else {
            Ok(Err(paths.into_iter().collect()))
        }
    })
    .await
}

/// A draft's preview link, and what the checks would like changed without requiring it.
pub struct Preview {
    pub url: String,
    pub hash: String,
    pub warnings: Vec<Problem>,
    /// Parts shown as their drafts, whose live versions differ, so publishing the page alone would
    /// look different.
    pub unpublished_parts: Vec<String>,
}

/// Renders `page`'s draft and its parts' drafts as publish would, without a canonical link, and writes it to the edge
/// at `/_drafts/<slug>/<hash>`, where anyone with the link can see it (ADR-042). Files go first,
/// so the page never loads before its CSS. Without edge settings nothing is written, but the link
/// is still returned.
pub async fn preview(
    site: &Site,
    page: &Page,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Preview, Vec<Problem>>> {
    let parts = Part::all_with_live(site.id).await?;
    let drafts = parts
        .iter()
        .map(|part| (part.name.clone(), part.draft_html.clone()))
        .collect();
    let names = part_names(&page.draft_html)?;
    let unpublished_parts = parts
        .iter()
        .filter(|part| names.contains(&part.name))
        .filter(|part| {
            part.live_version
                .as_ref()
                .is_some_and(|live| live.html != part.draft_html)
        })
        .map(|part| part.name.clone())
        .collect();
    let release = match Rendering::new(site, &drafts, None)
        .release(&page.draft_html, &page.path, pipeline)
        .await?
    {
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
        unpublished_parts,
    }))
}

/// `https://<primary host>`, which canonical links start with, if the site has a primary domain.
async fn primary_origin(site: &Site) -> laravel::Result<Option<String>> {
    Ok(site
        .primary_hostname()
        .await?
        .map(|hostname| format!("https://{hostname}")))
}

/// Renders a site's pages with its theme, as publish and preview serve them.
struct Rendering<'a> {
    site: &'a Site,
    parts: &'a Parts,
    /// What canonical links start with, or `None` to leave them out.
    origin: Option<String>,
    sitekey: Option<String>,
    elements_url: String,
}

impl<'a> Rendering<'a> {
    fn new(site: &'a Site, parts: &'a Parts, origin: Option<String>) -> Self {
        Self {
            site,
            parts,
            origin,
            sitekey: laravel::config().section::<Turnstile>().site_key.clone(),
            elements_url: format!("{ELEMENTS_PREFIX}{}.js", *ELEMENTS_HASH),
        }
    }

    /// `html`, a draft with its element ids, as it's served at `path`.
    async fn release(
        &self,
        html: &str,
        path: &str,
        pipeline: &impl Pipeline,
    ) -> laravel::Result<Result<Rendered, Vec<Problem>>> {
        let canonical_url = self.origin.as_ref().map(|origin| format!("{origin}{path}"));
        let options = ReleaseOptions {
            theme_css: &self.site.draft_css,
            parts: self.parts,
            path,
            canonical_url: canonical_url.as_deref(),
            sitekey: self.sitekey.as_deref(),
            elements_url: &self.elements_url,
            css_url: &|hash| format!("{ASSETS_PREFIX}{hash}.css"),
        };

        let filled = match self.parts.fill(html)? {
            Ok(filled) => filled,
            Err(problems) => return Ok(Err(problems)),
        };
        let missing = missing_media(self.site, &filled.html).await?;
        if !missing.is_empty() {
            return Ok(Err(filled.locate(missing)));
        }
        let release = match build_release(html, &options, pipeline).await? {
            Ok(release) => release,
            Err(problems) => return Ok(Err(problems)),
        };
        if release.draft_with_ids != html {
            return Err(laravel::Error::msg(
                "a saved draft lacks element ids; rendering it would hash differently each time",
            ));
        }
        Ok(Ok(release))
    }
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
        .map(|(line, url)| Problem::new(line, ProblemKind::UnknownMedia { url }))
        .collect())
}

/// Puts an earlier version of `page` live again, at the page's current path (spec 8.3): the one
/// with `hash`, or else the last one live before the current one with other content of its own. A
/// version that uses parts is rendered again from its source, with the parts live now. Any other
/// needs no compile: it holds its HTML and stylesheet.
pub async fn rollback(
    site: &Site,
    page: &mut Page,
    hash: Option<&str>,
    user: &User,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Published, PublishError>> {
    let live = match page.live_version_id {
        Some(id) => PageVersion::find(id).await?,
        None => None,
    };
    let target = match hash {
        Some(hash) => PageVersion::first_where(PageVersion::page_id.eq(page.id) & PageVersion::hash.eq(hash)).await?,
        None => previous_version(page, live.as_ref()).await?,
    };
    let Some(version) = target else {
        return Ok(Err(PublishError::NoVersion));
    };
    if live.is_some_and(|live| live.own_html() == version.own_html()) {
        return Ok(Err(PublishError::AlreadyLive));
    }
    if let Some(source) = &version.source_html {
        return publish_html(site, page, source, user, pipeline).await;
    }
    if let Some(clash) = form_clash(site.id, &[page.id], &version.forms).await? {
        return Ok(Err(clash));
    }

    *page = db::transaction_with_attempts(3, async |_| {
        Site::touch(site.id).await?;
        go_live(page, Some(&version), &page.path, None, user).await
    })
    .await?;

    Ok(Ok(Published {
        version,
        warnings: Vec::new(),
    }))
}

/// Takes `page` offline (spec 8.3), retiring the forms no other live page declares.
pub async fn unpublish(page: &mut Page, user: &User) -> laravel::Result<Result<(), PublishError>> {
    if page.live_version_id.is_none() {
        return Ok(Err(PublishError::NotLive));
    }

    *page = db::transaction_with_attempts(3, async |_| {
        Site::touch(page.site_id).await?;
        go_live(page, None, page.served_path(), None, user).await
    })
    .await?;

    Ok(Ok(()))
}

/// The newest version in the page's releases whose own content isn't what's `live`: a release that
/// only changed a part isn't one to go back to.
async fn previous_version(page: &Page, live: Option<&PageVersion>) -> laravel::Result<Option<PageVersion>> {
    let releases = Release::query()
        .filter(Release::page_id.eq(page.id) & Release::page_version_id.is_not_null())
        .order_by(Release::id.desc())
        .get()
        .await?;
    let mut seen: HashSet<u64> = live.map(|live| live.id).into_iter().collect();

    for id in releases.into_iter().filter_map(|release| release.page_version_id) {
        if !seen.insert(id) {
            continue;
        }
        let version = PageVersion::find_or_fail(id).await?;
        if live.is_none_or(|live| live.own_html() != version.own_html()) {
            return Ok(Some(version));
        }
    }
    Ok(None)
}

/// A form of `forms` that a live page other than those in `except` declares with different fields
/// (ADR-029).
async fn form_clash(site_id: u64, except: &[u64], forms: &[FormDefinition]) -> laravel::Result<Option<PublishError>> {
    for definition in forms {
        let Some(form) = Form::first_where(Form::site_id.eq(site_id) & Form::name.eq(&definition.name)).await? else {
            continue;
        };
        if form.fields.0 == definition.fields {
            continue;
        }
        let other = form.pages().query().filter(Page::id.is_not_in(except)).first().await?;
        if let Some(other) = other {
            return Ok(Some(PublishError::FormClash {
                form: definition.name.clone(),
                path: other.served_path().to_owned(),
            }));
        }
    }

    Ok(None)
}

/// The pages of a batch whose forms clash with a live page outside it, or with an earlier page in
/// it. The batch goes live together, so what its pages declare now doesn't matter.
async fn batch_form_clashes(
    site_id: u64,
    pages: &[(&Page, &str)],
    releases: &[Rendered],
) -> laravel::Result<Vec<(String, PublishError)>> {
    let ids: Vec<u64> = pages.iter().map(|(page, _)| page.id).collect();
    let mut declared: HashMap<&str, (&FormDefinition, &str)> = HashMap::new();
    let mut clashes = Vec::new();

    for ((page, _), release) in pages.iter().zip(releases) {
        let path = page.served_path();
        let forms = &release.outline.forms;
        let inside = forms.iter().find_map(|form| {
            let (first, other) = *declared.entry(&form.name).or_insert((form, path));
            (first.fields != form.fields).then(|| PublishError::FormClash {
                form: form.name.clone(),
                path: other.to_owned(),
            })
        });
        let clash = match inside {
            Some(clash) => Some(clash),
            None => form_clash(site_id, &ids, forms).await?,
        };
        clashes.extend(clash.map(|clash| (path.to_owned(), clash)));
    }
    Ok(clashes)
}

/// Moves `page`'s live pointer to `version` at `path`, or takes it offline from there, inside the
/// caller's transaction, which also marks the site changed: the release, the pointer and the forms
/// registry, together. Returns the page as it now is.
async fn go_live(
    page: &Page,
    version: Option<&PageVersion>,
    path: &str,
    part_release: Option<&PartRelease>,
    user: &User,
) -> laravel::Result<Page> {
    create!(Release {
        page_id: page.id,
        page_version_id: version.map(|version| version.id),
        user_id: Some(user.id),
        part_release_id: part_release.map(|release| release.id),
        path: path,
    })
    .await?;

    let mut page = page.clone();
    page.set_live_version_at(version, path).await?;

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

    Ok(page)
}
