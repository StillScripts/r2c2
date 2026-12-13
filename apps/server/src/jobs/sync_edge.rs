use std::collections::{BTreeSet, HashMap};

use futures::future;
use laravel::cache;
use laravel::prelude::*;
use laravel::queue::{Attempt, Queueable, job};
use serde_json::json;

use crate::edge::{
    CONCURRENT_PUTS, CSS, ELEMENTS_JS, ELEMENTS_PREFIX, Edge, HTML, JS, Put, asset_key, elements_key, live_key,
    put_all, route_key, sync_lock, version_key,
};
use crate::models::{Domain, Page, PageVersion, Release, Site, Stylesheet};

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

        site.ensure_address().await?;
        let synced = cache::lock(&sync_lock(site.id), 10.minutes())?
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

/// Deletes the route of a hostname the site no longer has, which `SyncEdge` can't see once its
/// row is gone. It holds the site's sync lock, so a sync that read the hostname before it was
/// removed can't write the route back afterwards.
#[derive(Queueable)]
pub struct ForgetHostname {
    pub site_id: u64,
    pub hostname: String,
}

#[job(name = "edge.forget-hostname", retry_for = 1.hours(), max_errors = 5, backoff = [5.seconds(), 30.seconds(), 2.minutes(), 10.minutes()])]
impl ForgetHostname {
    async fn handle(self, attempt: &Attempt) -> laravel::Result<()> {
        let Some(edge) = Edge::configured() else {
            return Ok(());
        };
        // Another site may have added the hostname since, and its sync owns the route now.
        if Domain::query()
            .filter(Domain::hostname.eq(&self.hostname))
            .exists()
            .await?
        {
            return Ok(());
        }
        let key = route_key(&self.hostname);
        let forgot = cache::lock(&sync_lock(self.site_id), 10.minutes())?
            .get(async || edge.delete_routes(std::slice::from_ref(&key)).await)
            .await?;
        if forgot.is_none() {
            attempt.release(10.seconds());
        }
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

    let ever_served: BTreeSet<String> = site
        .releases()
        .filter(Release::path.ne(""))
        .pluck(Release::path)
        .await?
        .into_iter()
        .collect();
    let stale: Vec<String> = ever_served
        .difference(&served)
        .map(|path| live_key(site.id, path))
        .collect();
    for batch in stale.chunks(CONCURRENT_PUTS) {
        future::try_join_all(batch.iter().map(|key| edge.delete(key))).await?;
    }

    let (writes, deletes) = routes(site).await?;
    tokio::try_join!(edge.put_routes(&writes), edge.delete_routes(&deletes))?;
    Ok(())
}

/// The KV entries each of the site's hostnames should hold, as `routeEntries` in
/// `packages/core/src/routing.ts` builds them: the KV writes and the keys to delete. The site's
/// entry carries its revision, which the edge caches pages under (ADR-043).
async fn routes(site: &Site) -> laravel::Result<(Vec<(String, String)>, Vec<String>)> {
    let domains = site.domains().get().await?;
    let address = site.address_hostname();
    let verified: Vec<&Domain> = domains.iter().filter(|domain| domain.verified_at.is_some()).collect();
    let primary = verified
        .iter()
        .find(|domain| Some(domain.id) == site.primary_domain_id)
        .or_else(|| verified.iter().find(|domain| domain.hostname == address));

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
            Some(primary) if domain.verified_at.is_some() => Some(if primary.id == domain.id {
                json!({ "site": site.id.to_string(), "status": status, "revision": site.revision.to_string() })
            } else {
                json!({ "redirect": format!("https://{}", primary.hostname) })
            }),
            _ => None,
        };
        match entry {
            Some(entry) => writes.push((key, entry.to_string())),
            None => deletes.push(key),
        }
    }

    Ok((writes, deletes))
}
