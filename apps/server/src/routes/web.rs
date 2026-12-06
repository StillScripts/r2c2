use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{access_tokens, home, pages, registration, session, sites};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-in", session::create);
        route.post("/sign-in", session::store);
        route.get("/sign-up", registration::create);
        route.post("/sign-up", registration::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/", home::show);
        route.get("/sites/{site}", sites::show);
        route.get("/sites/{site}/pages/{page}", pages::show);
        route.post("/sign-out", session::destroy);
        route.post("/access-tokens", access_tokens::store);
        route.delete("/access-tokens/{access_token}", access_tokens::destroy);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
