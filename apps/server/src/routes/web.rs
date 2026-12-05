use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;

use crate::http::handlers::{home, registration, session};

pub fn routes(route: &mut Router) {
    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/sign-in", session::create);
        route.post("/sign-in", session::store);
        route.get("/sign-up", registration::create);
        route.post("/sign-up", registration::store);
    });

    route.middleware(Authenticate).group(|route| {
        route.get("/", home::show);
        route.post("/sign-out", session::destroy);
    });

    route
        .fallback(async || laravel::abort(404))
        .without_middleware::<PreventRequestForgery>();
}
