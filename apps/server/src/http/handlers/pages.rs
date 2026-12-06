use laravel::auth::Authenticated;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;

use crate::models::{Page, PageSummary, ReleaseSummary, Site, SiteAccess, SitePolicy, SiteSummary, User};

/// A page of one of the user's sites and its history, read-only. Anyone else gets a 404, as on
/// the site.
pub async fn show(
    user: Authenticated<User>,
    Params((site, page)): Params<(String, String)>,
) -> laravel::Result<InertiaPage> {
    let SiteAccess::Allowed(site) = Site::authorized(&user, &site, SitePolicy::view).await? else {
        return Err(laravel::abort(404));
    };
    let page = Page::first_where(Page::site_id.eq(site.id) & Page::slug.eq(&page))
        .await?
        .or_abort(404)?;

    Ok(inertia::render(
        "Page",
        props! {
            view => user.view,
            site => SiteSummary::from(&*site),
            page => PageSummary::from(&page),
            releases => ReleaseSummary::all_for(&page).await?,
        },
    ))
}
