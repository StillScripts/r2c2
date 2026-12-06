use laravel::console::{Console, command};

use crate::edge::Edge;
use crate::jobs::SyncEdge;
use crate::models::Site;

/// Push sites to the edge (ADR-038): rebuild one now, or queue the sites that are behind.
#[command("edge:sync")]
pub async fn edge_sync(
    /// The site's slug: rebuild it from the database now.
    slug: Option<String>,
    /// Queue a sync for every site whose edge is behind its revision.
    #[arg(long, conflicts_with = "slug")]
    behind: bool,
    /// Queue a full rebuild of every site.
    #[arg(long, conflicts_with_all = ["slug", "behind"])]
    all: bool,
    console: &mut Console,
) -> laravel::Result<u8> {
    if Edge::configured().is_none() {
        console.error("The edge isn't configured: set the R2_* and CLOUDFLARE_* variables.");
        return Ok(1);
    }

    if let Some(slug) = slug {
        let Some(site) = Site::first_where(Site::slug.eq(&slug)).await? else {
            console.error(format!("There's no site `{slug}`."));
            return Ok(1);
        };
        site.ensure_address().await?;
        let revision = Site::bump_revision(site.id).await?;
        SyncEdge {
            site_id: site.id,
            revision,
        }
        .dispatch_sync()
        .await?;
        console.success(format!("Synced `{slug}` at revision {revision}."));
        return Ok(0);
    }

    if all {
        for site in Site::all().await? {
            site.ensure_address().await?;
            Site::touch(site.id).await?;
        }
        console.success("Queued a sync of every site.");
        return Ok(0);
    }

    if behind {
        let sites = Site::query()
            .filter(Site::revision.ne(Site::synced_revision))
            .get()
            .await?;
        for site in &sites {
            console.line(format!(
                "{}: revision {}, synced {}",
                site.slug, site.revision, site.synced_revision
            ));
            site.ensure_address().await?;
            SyncEdge {
                site_id: site.id,
                revision: site.revision,
            }
            .dispatch()
            .await?;
        }
        console.success(format!("Queued {} site(s).", sites.len()));
        return Ok(0);
    }

    console.error("Name a site, or pass --behind or --all.");
    Ok(1)
}
