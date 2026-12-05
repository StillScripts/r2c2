use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Page as SitePage, Site, User};

/// A page as the site's page list shows it.
#[derive(Serialize)]
struct PageRow {
    slug: String,
    title: String,
    path: String,
    live: bool,
    updated_at: Timestamp,
}

/// A site's pages, for its members only: anyone else gets a 404, so a slug doesn't give
/// away that a site exists.
pub async fn show(user: Authenticated<User>, Params(slug): Params<String>) -> laravel::Result<Page> {
    let site = Site::for_member(&user, &slug).await?.or_abort(404)?;
    let pages = SitePage::query()
        .filter(SitePage::site_id.eq(site.id))
        .order_by(SitePage::path)
        .get()
        .await?;

    Ok(inertia::render(
        "Site",
        props! {
            view => user.view,
            site => props! {
                name => site.name.clone(),
                slug => site.slug.clone(),
                role => site.join.role,
            },
            pages => pages
                .into_iter()
                .map(|page| PageRow {
                    live: page.live_version_id.is_some(),
                    slug: page.slug,
                    title: page.title,
                    path: page.path,
                    updated_at: page.updated_at,
                })
                .collect::<Vec<_>>(),
        },
    ))
}
