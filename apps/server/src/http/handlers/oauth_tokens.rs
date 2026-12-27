use laravel::prelude::*;
use serde_json::{Value, json};

use crate::models::{AuthorizationCode, Connection, TokenPair};
use crate::oauth::{self, Params};

/// Gives an assistant its tokens, for a code or a refresh token.
pub async fn store(request: Request) -> laravel::Result<impl IntoResponse> {
    let params = Params::parse(request.content().cloned().unwrap_or_default());
    let (status, body) = match exchange(&params).await? {
        Ok(tokens) => (
            200,
            json!({
                "access_token": tokens.access,
                "token_type": "Bearer",
                "expires_in": TokenPair::ACCESS_SECONDS,
                "refresh_token": tokens.refresh,
                "scope": oauth::SCOPE,
            }),
        ),
        Err(error) => (400, error),
    };

    Ok(Response::new(Json(body))
        .with_status(status)
        .with_header("cache-control", "no-store"))
}

async fn exchange(params: &Params) -> laravel::Result<Result<TokenPair, Value>> {
    let Some(grant_type) = params.one("grant_type") else {
        return Ok(error("invalid_request", "grant_type is required, once."));
    };
    let Some(client_id) = params.one("client_id") else {
        return Ok(error("invalid_request", "client_id is required, once."));
    };
    if !params.is_for_mcp() {
        return Ok(error("invalid_target", "Tokens are only for this MCP server."));
    }

    let tokens = match grant_type {
        "authorization_code" => {
            let (Some(code), Some(redirect_uri), Some(verifier)) = (
                params.one("code"),
                params.one("redirect_uri"),
                params.one("code_verifier"),
            ) else {
                return Ok(error(
                    "invalid_request",
                    "code, redirect_uri and code_verifier are required, once each.",
                ));
            };
            AuthorizationCode::redeem(code, client_id, redirect_uri, verifier).await?
        }
        "refresh_token" => {
            let Some(refresh) = params.one("refresh_token") else {
                return Ok(error("invalid_request", "refresh_token is required, once."));
            };
            Connection::renew(refresh, client_id).await?
        }
        _ => {
            return Ok(error(
                "unsupported_grant_type",
                "Only authorization_code and refresh_token are supported.",
            ));
        }
    };

    Ok(tokens.map_or_else(|| error("invalid_grant", "That's no longer valid. Connect again."), Ok))
}

fn error(error: &str, description: &str) -> Result<TokenPair, Value> {
    Err(json!({ "error": error, "error_description": description }))
}
