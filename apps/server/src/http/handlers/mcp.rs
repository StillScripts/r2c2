use laravel::auth::Authenticated;
use laravel::prelude::*;
use tower::ServiceExt;

use crate::mcp::{Caller, SERVICE};
use crate::models::User;

/// Hands the request to the MCP server, as the user its access token belongs to.
pub async fn handle(Authenticated(user): Authenticated<User>, request: Request) -> laravel::Result<impl IntoResponse> {
    let request_id = request.id().map(str::to_owned);
    let mut request = request.into_http();
    request.extensions_mut().insert(Caller::new(user, request_id)?);

    let Ok(response) = SERVICE.clone().oneshot(request).await;
    Ok(response)
}
