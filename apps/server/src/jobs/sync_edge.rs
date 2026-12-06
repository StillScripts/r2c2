use std::collections::{BTreeSet, HashMap};

use futures::future;
use laravel::cache;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::json;

use crate::edge::{
    CSS, ELEMENTS_JS, ELEMENTS_PREFIX, Edge, HTML, JS, asset_key, elements_key, live_key, route_key, version_key,
};
use crate::models::{Domain, Page, PageVersion, Release, Site, Stylesheet};

/// How many R2 writes a sync runs at once.
const CONCURRENT_PUTS: usize = 8;

/// Writes a site's whole edge state from the database (spec 8.4, ADR-038), as of `revision`.
/// `Site::touch` dispatches it; `edge:sync` runs it by hand.
#[derive(Queueable)]
pub struct SyncEdge {
    pub site_id: u64,
    pub revision: i64,
}

#[job(name = "edge.sync", retry_for = 1.hours(), max_errors = 5, backoff = [5.seconds(), 30.seconds(), 2.minutes(), 10.minutes()])]
impl SyncEdge {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Some(site) = Site::find(self.site_id).await? else {
            return Ok(());
        };
        if site.revision > self.revision || site.synced_revision >= self.revision {
            return Ok(());
        }
        let Some(edge) = Edge::configured() else {
            tracing::info!(site = site.id, "skipping edge sync: the Cloudflare settings aren't set");
            return Ok(());
        };

        let synced = cache::lock(&format!("edge-sync:{}", site.id), 10.minutes())?
            .get(async || sync(&edge, &site).await)
            .await?;
        if synced.is_none() {
            attempt.release(10.seconds());
            return Ok(());
        }

        Site::query()
            .filter(Site::id.eq(site.id) & Site::synced_revision.lt(self.revision))
            .update()
            .synced_revision(self.revision)
            .await?;

        Ok(())
    }
}

/// Files first, then live copies, then routes, so the Worker never serves a page whose CSS
/// isn't there yet.
async fn sync(edge: &Edge, site: &Site) -> laravel::Result<()> {
    let pages = Page::query()
        .filter(Page::site_id.eq(site.id) & Page::live_version_id.is_not_null())
        .get()
        .await?;
    let versions: HashMap<u64, PageVersion> = PageVersion::query()
        .filter(PageVersion::id.is_in(pages.iter().filter_map(|page| page.live_version_id).collect::<Vec<_>>()))
        .get()
        .await?
        .into_iter()
        .map(|version| (version.id, version))
        .collect();
    let stylesheets = Stylesheet::query()
        .filter(
            Stylesheet::id.is_in(
                versions
                    .values()
                    .map(|version| version.stylesheet_id)
                    .collect::<Vec<_>>(),
            ),
        )
        .get()
        .await?;

    let mut files = Vec::new();
    for version in versions.values() {
        files.push(Put::file(version_key(site.id, &version.hash), &version.html, HTML));
    }
    for stylesheet in &stylesheets {
        files.push(Put::file(
            asset_key(site.id, &stylesheet.hash, "css"),
            &stylesheet.css,
            CSS,
        ));
    }
    if versions.values().any(|version| version.html.contains(ELEMENTS_PREFIX)) {
        files.push(Put::file(elements_key(), ELEMENTS_JS, JS));
    }
    put_all(edge, &files).await?;

    let mut served = BTreeSet::new();
    let mut copies = Vec::new();
    for page in &pages {
        let Some(version) = page.live_version_id.and_then(|id| versions.get(&id)) else {
            continue;
        };
        served.insert(page.served_path().to_owned());
        copies.push(Put {
            key: live_key(site.id, page.served_path()),
            body: &version.html,
            content_type: HTML,
            metadata: vec![("page", page.id.to_string()), ("hash", version.hash.clone())],
        });
    }
    put_all(edge, &copies).await?;

    let site_pages = Page::query().filter(Page::site_id.eq(site.id)).pluck(Page::id).await?;
    let ever_served: BTreeSet<String> = Release::query()
        .filter(Release::page_id.is_in(site_pages) & Release::path.ne(""))
        .pluck(Release::path)
        .await?
        .into_iter()
        .collect();
    for path in ever_served.difference(&served) {
        edge.delete(&live_key(site.id, path)).await?;
    }

    let (writes, deletes) = routes(site).await?;
    edge.put_routes(&writes).await?;
    edge.delete_routes(&deletes).await
}

/// One object to write.
struct Put<'a> {
    key: String,
    body: &'a str,
    content_type: &'static str,
    metadata: Vec<(&'static str, String)>,
}

impl<'a> Put<'a> {
    fn file(key: String, body: &'a str, content_type: &'static str) -> Self {
        Self {
            key,
            body,
            content_type,
            metadata: Vec::new(),
        }
    }

    async fn send(&self, edge: &Edge) -> laravel::Result<()> {
        let metadata: Vec<(&str, &str)> = self
            .metadata
            .iter()
            .map(|(name, value)| (*name, value.as_str()))
            .collect();
        edge.put(&self.key, self.body, self.content_type, &metadata).await
    }
}

async fn put_all(edge: &Edge, puts: &[Put<'_>]) -> laravel::Result<()> {
    for batch in puts.chunks(CONCURRENT_PUTS) {
        future::try_join_all(batch.iter().map(|put| put.send(edge))).await?;
    }
    Ok(())
}

/// The KV entries each of the site's hostnames should hold, as `routeEntries` in
/// `packages/core/src/routing.ts` builds them: the KV writes and the keys to delete.
async fn routes(site: &Site) -> laravel::Result<(Vec<(String, String)>, Vec<String>)> {
    let domains = Domain::query().filter(Domain::site_id.eq(site.id)).get().await?;
    let address = site.address_hostname();
    let verified = |domain: &&Domain| domain.verified_at.is_some();
    let primary = domains
        .iter()
        .filter(verified)
        .find(|domain| Some(domain.id) == site.primary_domain_id)
        .or_else(|| {
            domains
                .iter()
                .filter(verified)
                .find(|domain| domain.hostname == address)
        });

    let status = if site.launched_at.is_some() {
        "live"
    } else {
        "coming-soon"
    };
    let mut writes = Vec::new();
    let mut deletes = Vec::new();
    for domain in &domains {
        let key = route_key(&domain.hostname);
        let entry = match primary {
            _ if domain.verified_at.is_none() => None,
            Some(primary) if primary.id == domain.id => Some(json!({ "site": site.id.to_string(), "status": status })),
            Some(primary) => Some(json!({ "redirect": format!("https://{}", primary.hostname) })),
            None => None,
        };
        match entry {
            Some(entry) => writes.push((key, entry.to_string())),
            None => deletes.push(key),
        }
    }

    Ok((writes, deletes))
}
