use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};
use laravel::prelude::*;

use crate::models::{Media, PageSummary, Site, SiteAccess, SitePolicy, SiteSummary, User};

/// A site's pages, for its members only: anyone else gets a 404, so a slug doesn't give
/// away that a site exists.
pub async fn show(user: Authenticated<User>, Params(slug): Params<String>) -> laravel::Result<Page> {
    let SiteAccess::Allowed(site) = Site::authorized(&user, &slug, SitePolicy::view).await? else {
        return Err(laravel::abort(404));
    };

    Ok(inertia::render(
        "Site",
        props! {
            view => user.view,
            pages => PageSummary::all_for(&site).await?,
            media => Media::all_for(&site).await?,
            host => site.served_hostname().await?,
            site => SiteSummary::from(&*site),
        },
    ))
}
