mod handle_inertia_requests;

use laravel::http::{Next, Redirect, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

use crate::domains::{self, PROBE_PATH};
use crate::models::Site;

/// Where Caddy asks whether it may get a certificate for a root domain (`deploy/Caddyfile`).
const ALLOWED_PATH: &str = "/domains/allowed";

/// Answers the root client domains Caddy sends here (ADR-045): Caddy's question before it gets a
/// certificate, the check that a domain reaches us, and the redirect to the site's primary domain.
/// Prepended to the global middleware, because `TrustHosts` would refuse these hosts with a 400.
#[middleware]
pub async fn root_domains(request: Request, next: Next) -> laravel::Result<Response> {
    // Only Caddy, on this machine, asks; through the tunnel or Caddy the client is someone else.
    if request.path() == ALLOWED_PATH && request.ip().is_loopback() {
        let asked = request
            .uri()
            .query()
            .into_iter()
            .flat_map(|query| query.split('&'))
            .find_map(|pair| pair.strip_prefix("domain="));
        let allowed = match asked {
            Some(host) => domains::root_domain(host).await?.is_some(),
            None => false,
        };
        return Ok(Response::new(()).with_status(if allowed { 200 } else { 404 }));
    }

    let Some(domain) = domains::root_domain(&request.host()).await? else {
        return Ok(next.run(request).await);
    };
    if request.path() == PROBE_PATH {
        return Ok(Response::new(domain.hostname));
    }
    let site = Site::find_or_fail(domain.site_id).await?;
    let path = request.uri().path_and_query().map_or("/", |path| path.as_str());
    Ok(Redirect::to(format!("https://{}{path}", site.served_hostname().await?))
        .status(301)
        .into_response())
}

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Keeps search engines out of the Loft and its front door: only the public home page is indexed.
#[middleware]
pub async fn noindex(request: Request, next: Next) -> Response {
    next.run(request).await.with_header("x-robots-tag", "noindex")
}
