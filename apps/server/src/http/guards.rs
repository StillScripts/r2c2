use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::prelude::*;

use crate::models::{AccessToken, User};

/// Authenticates the MCP server's requests by a personal access token in the
/// `Authorization: Bearer` header.
#[singleton]
pub struct AccessTokens;

impl RequestGuard for AccessTokens {
    type User = User;

    async fn user(&self, request: &Request) -> laravel::Result<Option<User>> {
        match request.bearer_token() {
            Some(token) => AccessToken::authenticate(token).await,
            None => Ok(None),
        }
    }
}
