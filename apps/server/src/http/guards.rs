use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;

use crate::models::{AccessToken, Connection, User};
use crate::oauth;

/// Authenticates the MCP server's requests by the `Authorization: Bearer` header: a personal
/// access token, or one an assistant got through OAuth.
#[singleton]
pub struct AccessTokens;

impl RequestGuard for AccessTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        let token = request.bearer_token();
        if let Some(token) = token {
            if let Some(user) = Connection::authenticate(token).await? {
                return Ok(Some(user));
            }
            if let Some(user) = AccessToken::authenticate(token).await? {
                return Ok(Some(user));
            }
        }

        // Tells an assistant where to start connecting (RFC 9728).
        let mut challenge = format!(
            r#"Bearer resource_metadata="{}/.well-known/oauth-protected-resource/api/mcp", scope="{}""#,
            oauth::issuer(),
            oauth::SCOPE
        );
        if token.is_some() {
            challenge.push_str(r#", error="invalid_token""#);
        }
        Err(laravel::abort_with(401, "Unauthenticated.").with_header("www-authenticate", challenge))
    }
}
