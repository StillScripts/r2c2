//! The rules for connecting an assistant to the MCP server with OAuth 2.1 (ADR-046): which
//! assistants may ask, where each may be answered, and what a valid request looks like. The
//! codes and tokens themselves are models.

use base64::Engine;
use base64::prelude::BASE64_URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};
use url::Url;
use url::form_urlencoded;

/// The one thing a connection grants: working on your sites as you.
pub const SCOPE: &str = "loft";

/// An assistant that may connect, known by the address of its client ID metadata document.
#[derive(Debug, PartialEq)]
pub struct Client {
    pub id: &'static str,
    pub name: &'static str,
    redirect_uris: &'static [&'static str],
}

/// Fixed rather than fetched, so the server never requests an address a stranger chose.
const CLIENTS: [Client; 3] = [
    Client {
        id: "https://claude.ai/oauth/mcp-oauth-client-metadata",
        name: "Claude",
        redirect_uris: &["https://claude.ai/api/mcp/auth_callback"],
    },
    Client {
        id: "https://claude.ai/oauth/claude-code-client-metadata",
        name: "Claude Code",
        redirect_uris: &["http://localhost/callback", "http://127.0.0.1/callback"],
    },
    Client {
        id: "https://chatgpt.com/oauth/client.json",
        name: "ChatGPT",
        redirect_uris: &["https://chatgpt.com/connector_platform_oauth_redirect"],
    },
];

impl Client {
    pub fn find(id: &str) -> Option<&'static Self> {
        CLIENTS.iter().find(|client| client.id == id)
    }

    /// Whether the client may be answered at `uri`. An app on the person's own computer listens on
    /// whichever port is free, so only a plain-HTTP (localhost) address may add one. It has to be
    /// written as the parser writes it, so what's checked here is what the browser follows.
    fn allows(&self, uri: &str) -> bool {
        self.redirect_uris.contains(&uri)
            || Url::parse(uri).is_ok_and(|mut url| {
                url.as_str() == uri
                    && url.scheme() == "http"
                    && url.set_port(None).is_ok()
                    && self.redirect_uris.contains(&url.as_str())
            })
    }
}

/// This server's name as an authorization server: `APP_URL`, never the address a request used.
pub fn issuer() -> String {
    laravel::config().app.url.trim_end_matches('/').to_owned()
}

/// The MCP server's address, which is also the only resource a token is for.
pub fn mcp_url() -> String {
    format!("{}/api/mcp", issuer())
}

/// Where the MCP server says how to connect to it (RFC 9728).
pub fn resource_metadata_url() -> String {
    format!("{}/.well-known/oauth-protected-resource/api/mcp", issuer())
}

/// A request to connect that a person may be asked about.
#[derive(Debug)]
pub struct AuthorizationRequest {
    pub client: &'static Client,
    pub redirect_uri: String,
    pub code_challenge: String,
    state: Option<String>,
}

/// Why a request to connect can't go ahead.
#[derive(Debug)]
pub enum Refusal {
    /// It isn't from an assistant we know, at an address that's its own, so nobody is redirected.
    Untrusted,
    /// The assistant is told at this address.
    Redirect(String),
}

impl AuthorizationRequest {
    /// Reads the raw query: the framework trims input, and `state` must go back exactly as it came.
    pub fn parse(query: &str) -> Result<Self, Refusal> {
        let params = Params::parse(query);
        let (Some(client_id), Some(redirect_uri)) = (params.one("client_id"), params.one("redirect_uri")) else {
            return Err(Refusal::Untrusted);
        };
        let Some(client) = Client::find(client_id).filter(|client| client.allows(redirect_uri)) else {
            tracing::warn!(client_id, redirect_uri, "refused an unknown OAuth client or redirect");
            return Err(Refusal::Untrusted);
        };

        let request = Self {
            client,
            redirect_uri: redirect_uri.to_owned(),
            code_challenge: params.one("code_challenge").unwrap_or_default().to_owned(),
            state: params.one("state").map(str::to_owned),
        };
        match request.error(&params) {
            Some((error, description)) => Err(Refusal::Redirect(request.refused(error, description))),
            None => Ok(request),
        }
    }

    fn error(&self, params: &Params) -> Option<(&'static str, &'static str)> {
        let repeated = ["response_type", "code_challenge", "code_challenge_method", "state"]
            .into_iter()
            .any(|name| params.all(name).count() > 1);
        if repeated {
            return Some(("invalid_request", "A parameter is repeated."));
        }
        match params.one("response_type") {
            Some("code") => {}
            Some(_) => return Some(("unsupported_response_type", "Only response_type=code is supported.")),
            None => return Some(("invalid_request", "response_type is required.")),
        }
        let digest = BASE64_URL_SAFE_NO_PAD.decode(&self.code_challenge);
        if params.one("code_challenge_method") != Some("S256") || !digest.is_ok_and(|digest| digest.len() == 32) {
            return Some(("invalid_request", "An S256 code_challenge is required."));
        }
        (!params.is_for_mcp()).then_some(("invalid_target", "Tokens are only for this MCP server."))
    }

    /// Where the browser goes next, with the assistant's answer.
    pub fn answered(&self, answer: &[(&str, &str)]) -> String {
        let query = form_urlencoded::Serializer::new(String::new())
            .extend_pairs(answer)
            .extend_pairs(self.state.iter().map(|state| ("state", state)))
            .append_pair("iss", &issuer())
            .finish();
        format!("{}?{query}", self.redirect_uri)
    }

    pub fn refused(&self, error: &str, description: &str) -> String {
        self.answered(&[("error", error), ("error_description", description)])
    }

    /// Where the browser goes next, as people know it.
    pub fn destination(&self) -> Option<String> {
        Some(Url::parse(&self.redirect_uri).ok()?.host_str()?.to_owned())
    }

    /// Whether the answer goes to an app on the person's own computer, which could be any app.
    pub fn is_local(&self) -> bool {
        self.redirect_uri.starts_with("http:")
    }
}

/// Whether `verifier` is the secret behind an S256 `challenge` (RFC 7636).
pub fn proves(verifier: &str, challenge: &str) -> bool {
    BASE64_URL_SAFE_NO_PAD.encode(Sha256::digest(verifier)) == challenge
}

/// A query or form body's parameters, which OAuth doesn't let a client repeat.
pub struct Params(Vec<(String, String)>);

impl Params {
    pub fn parse(encoded: impl AsRef<[u8]>) -> Self {
        Self(form_urlencoded::parse(encoded.as_ref()).into_owned().collect())
    }

    fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> {
        self.0
            .iter()
            .filter(move |(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    /// The parameter's value, or `None` when it's missing or repeated.
    pub fn one<'a>(&'a self, name: &'a str) -> Option<&'a str> {
        let mut values = self.all(name);
        values.next().filter(|_| values.next().is_none())
    }

    /// Whether every `resource` asked for (RFC 8707) is the MCP server. Leaving it out is fine.
    pub fn is_for_mcp(&self) -> bool {
        let mcp_url = mcp_url();
        self.all("resource").all(|resource| resource == mcp_url)
    }
}
