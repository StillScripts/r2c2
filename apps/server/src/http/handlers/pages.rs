use laravel::auth::Authenticated;
use laravel::inertia::{self, Page as InertiaPage, props};
use laravel::prelude::*;

use crate::html::PipelineWorker;
use crate::models::{Page, PageSummary, ReleaseSummary, Site, SiteAccess, SitePolicy, SiteSummary, User};
use crate::publishing;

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
            page => PageSummary::of(&page).await?,
            releases => ReleaseSummary::all_for(&page).await?,
        },
    ))
}

/// Renders the page's draft to its preview link on the site's own domain and sends the user
/// there (ADR-042). A draft the theme no longer accepts can't be previewed until it's fixed.
pub async fn preview(
    user: Authenticated<User>,
    Params((site, page)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let SiteAccess::Allowed(site) = Site::authorized(&user, &site, SitePolicy::edit_pages).await? else {
        return Err(laravel::abort(404));
    };
    let page = Page::first_where(Page::site_id.eq(site.id) & Page::slug.eq(&page))
        .await?
        .or_abort(404)?;

    match publishing::preview(&site, &page, &PipelineWorker::configured()).await? {
        Ok(preview) => Ok(Redirect::to(preview.url)),
        Err(_) => Err(laravel::abort(422)),
    }
}
