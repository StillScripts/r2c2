use laravel::prelude::*;
use serde_json::{Value, json};

use crate::oauth;

/// How to connect to the MCP server (RFC 9728).
pub async fn resource() -> Json<Value> {
    Json(json!({
        "resource": oauth::mcp_url(),
        "resource_name": "Lofty",
        "authorization_servers": [oauth::issuer()],
        "scopes_supported": [oauth::SCOPE],
        "bearer_methods_supported": ["header"],
    }))
}

/// What this authorization server can do (RFC 8414). Claude and ChatGPT only use their own fixed
/// client IDs when it lists `none`, client ID metadata documents and `iss`.
pub async fn server() -> Json<Value> {
    let issuer = oauth::issuer();
    Json(json!({
        "authorization_endpoint": format!("{issuer}/oauth/authorize"),
        "token_endpoint": format!("{issuer}/oauth/token"),
        "issuer": issuer,
        "scopes_supported": [oauth::SCOPE, "offline_access"],
        "response_types_supported": ["code"],
        "response_modes_supported": ["query"],
        "grant_types_supported": ["authorization_code", "refresh_token"],
        "code_challenge_methods_supported": ["S256"],
        "token_endpoint_auth_methods_supported": ["none"],
        "client_id_metadata_document_supported": true,
        "authorization_response_iss_parameter_supported": true,
    }))
}
