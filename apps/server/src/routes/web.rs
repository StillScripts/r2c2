use laravel::auth::{Authenticate, RedirectIfAuthenticated, RequireVerifiedEmail};
use laravel::http::middleware::{PreventRequestForgery, Throttle};
use laravel::prelude::*;
use laravel::session::StartSession;

use laravel::inertia;

use crate::http::middleware::{HandleInertiaRequests, noindex};

use crate::http::handlers::{
    access_tokens, domains, home, media, pages, password_resets, registration, session, sites, verification, welcome,
};

pub fn routes(route: &mut Router) {
    // The public home page is the same for everyone and sets no cookies, so Cloudflare can cache it.
    route
        .without_middleware::<StartSession>()
        .without_middleware::<PreventRequestForgery>()
        .without_middleware::<inertia::Adapter<HandleInertiaRequests>>()
        .group(|route| {
            route.get("/", welcome::show);
        });

    route
        .middleware(noindex)
        .middleware(RedirectIfAuthenticated)
        .group(|route| {
            route.get("/sign-in", session::create);
            route.post("/sign-in", session::store);
            route.get("/sign-up", registration::create);
            route.post("/sign-up", registration::store);
            route.get("/forgot-password", password_resets::create);
            route
                .post("/forgot-password", password_resets::store)
                .middleware(Throttle::per_minute(6).bucket("password-reset-send"));
            route.get("/reset-password/{token}", password_resets::edit);
            route
                .post("/reset-password", password_resets::update)
                .middleware(Throttle::per_minute(6).bucket("password-reset-save"));
        });

    route.middleware(noindex).middleware(Authenticate).group(|route| {
        route.post("/sign-out", session::destroy);
        route.get("/verify-email", verification::notice);
        route
            .post("/verify-email", verification::resend)
            .middleware(Throttle::per_minute(6).bucket("verification-resend"));
        route
            .get("/verify-email/{id}/{hash}", verification::verify)
            .middleware(Throttle::per_minute(6).bucket("verification-verify"));
    });

    route
        .middleware(noindex)
        .middleware(Authenticate)
        .middleware(RequireVerifiedEmail)
        .group(|route| {
            route.get("/home", home::show);
            route.get("/sites/{site}", sites::show);
            route.post("/sites/{site}/media", media::store);
            route.delete("/sites/{site}/media/{file}", media::destroy);
            route.post("/sites/{site}/domains", domains::store);
            route.put("/sites/{site}/domains/{domain}", domains::update);
            route.delete("/sites/{site}/domains/{domain}", domains::destroy);
            route.get("/sites/{site}/pages/{page}", pages::show);
            route.get("/sites/{site}/pages/{page}/preview", pages::preview);
            route.post("/access-tokens", access_tokens::store);
            route.delete("/access-tokens/{access_token}", access_tokens::destroy);
        });

    route.fallback(async || laravel::abort(404));
}
