mod handle_inertia_requests;

use laravel::http::{Next, middleware};
use laravel::prelude::*;

pub use handle_inertia_requests::HandleInertiaRequests;

#[middleware]
pub async fn example_middleware(request: Request, next: Next) -> Response {
    next.run(request).await
}

/// Keeps search engines out of the Loft and its front door: only the public home page is indexed.
#[middleware]
pub async fn noindex(request: Request, next: Next) -> Response {
    next.run(request).await.with_header("x-robots-tag", "noindex")
}
