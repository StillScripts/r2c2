use laravel::auth::Authenticate;
use laravel::http::middleware::LimitBody;
use laravel::prelude::*;
use serde_json::json;

use crate::http::guards::AccessTokens;
use crate::http::handlers::{enquiries, mcp};
use crate::models::MAX_ENQUIRY_BYTES;

pub fn routes(route: &mut Router) {
    route.get("/version", async || Json(json!({ "laravel": laravel::VERSION })));

    // Signed by the edge, not authenticated: the handler checks the signature.
    route
        .post("/enquiries", enquiries::store)
        .middleware(LimitBody::bytes(MAX_ENQUIRY_BYTES));

    route.middleware(Authenticate::via::<AccessTokens>()).group(|route| {
        route.any("/mcp", mcp::handle);
    });

    route.fallback(async || laravel::abort(404));
}
