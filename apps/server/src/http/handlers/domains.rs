use laravel::auth::Authenticated;
use laravel::prelude::*;
use laravel::validation::InvalidInput;

use crate::domains::DomainError;
use crate::models::{Site, SiteAccess, SitePolicy, User};

#[laravel::input]
#[validate(authenticated)]
pub struct NewDomain {
    // `Site::add_domain` reads the hostname and says what's wrong with it.
    #[validate(required)]
    hostname: String,
}

/// Adds a domain to a site from the Loft, as `add_domain` does over MCP (ADR-044).
pub async fn store(
    user: Authenticated<User>,
    Params(slug): Params<String>,
    Valid(form): Valid<NewDomain>,
) -> laravel::Result<Redirect> {
    let site = owned_site(&user, &slug).await?;
    site.add_domain(&form.hostname, Some(&user))
        .await?
        .map_err(|error| refused("hostname", error))?;

    Ok(Redirect::back())
}

/// Makes one of the site's verified domains its primary domain, the one it's served from.
pub async fn update(
    user: Authenticated<User>,
    Params((slug, hostname)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let mut site = owned_site(&user, &slug).await?;
    site.make_primary(&hostname, Some(&user))
        .await?
        .map_err(|error| refused("domain", error))?;

    Ok(Redirect::back())
}

/// Takes a domain off the site. If it was the primary domain, the site goes back to its address.
pub async fn destroy(
    user: Authenticated<User>,
    Params((slug, hostname)): Params<(String, String)>,
) -> laravel::Result<Redirect> {
    let site = owned_site(&user, &slug).await?;
    site.remove_domain(&hostname, Some(&user))
        .await?
        .map_err(|error| refused("domain", error))?;

    Ok(Redirect::back())
}

/// The site, if `user` may manage its domains: other members get a 403, anyone else a 404.
async fn owned_site(user: &User, slug: &str) -> laravel::Result<Site> {
    match Site::authorized(user, slug, SitePolicy::manage_domains).await? {
        SiteAccess::Allowed(site) => Ok(site.model),
        SiteAccess::Forbidden => Err(laravel::abort(403)),
        SiteAccess::NotFound => Err(laravel::abort(404)),
    }
}

fn refused(field: &str, error: DomainError) -> laravel::Error {
    let mut errors = InvalidInput::new();
    errors.add(field, error.to_string());
    errors.into()
}
