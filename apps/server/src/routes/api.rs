use laravel::auth::Authenticate;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::AccessTokens;
use crate::http::handlers::mcp;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    route.middleware(Authenticate::via::<AccessTokens>()).group(|route| {
        route.any("/mcp", mcp::handle);
    });

    route.fallback(async || laravel::abort(404));
}
