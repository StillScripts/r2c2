//! The MCP server: the tools an assistant uses to work on a user's sites (ADR-032, ADR-033).

use std::sync::LazyLock;

use http::request::Parts;
use laravel::context::Context;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::Extension;
use rmcp::handler::server::wrapper::Json;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::{Role, Site, User};

/// The user whose access token authenticated the request, and the request's context, which the
/// MCP handler adds to it.
///
/// rmcp runs tools on tasks of its own, which start without Laravel's context, so tools run their
/// work through [`Caller::run`] to have the database and other helpers.
#[derive(Clone)]
pub struct Caller {
    user: User,
    context: Context,
}

impl Caller {
    pub fn new(user: User) -> laravel::Result<Self> {
        let context =
            Context::current().ok_or_else(|| laravel::Error::msg("MCP requests run inside the application"))?;

        Ok(Self { user, context })
    }

    async fn run<T, F>(self, action: impl FnOnce(User) -> F) -> Result<T, ErrorData>
    where
        F: Future<Output = laravel::Result<T>>,
    {
        self.context.scope(action(self.user)).await.map_err(internal)
    }
}

#[derive(Clone)]
pub struct Loft {
    tool_router: ToolRouter<Self>,
}

/// A site the caller belongs to.
#[derive(Serialize, JsonSchema)]
pub struct SiteSummary {
    pub name: String,
    pub slug: String,
    pub role: String,
}

#[derive(Serialize, JsonSchema)]
pub struct Sites {
    pub sites: Vec<SiteSummary>,
}

#[tool_router]
impl Loft {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "List the sites you can work on, with your role on each.")]
    async fn list_sites(&self, Extension(parts): Extension<Parts>) -> Result<Json<Sites>, ErrorData> {
        caller(&parts)?.run(list_sites).await.map(Json)
    }
}

async fn list_sites(user: User) -> laravel::Result<Sites> {
    let sites = user
        .sites()
        .joined()
        .query(|sites| sites.order_by(Site::name))
        .get()
        .await?;

    Ok(Sites {
        sites: sites
            .into_iter()
            .map(|site| SiteSummary {
                role: role(site.join.role).into(),
                name: site.name.clone(),
                slug: site.slug.clone(),
            })
            .collect(),
    })
}

#[tool_handler(
    router = self.tool_router,
    name = "loft",
    instructions = "Work on the user's R2C2 websites: their sites, pages and drafts."
)]
impl ServerHandler for Loft {}

impl Default for Loft {
    fn default() -> Self {
        Self::new()
    }
}

/// Served statelessly: each request carries its own token and stands alone, so any server
/// instance can answer it.
pub static SERVICE: LazyLock<StreamableHttpService<Loft, NeverSessionManager>> = LazyLock::new(|| {
    StreamableHttpService::new(
        || Ok(Loft::new()),
        NeverSessionManager::default().into(),
        StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            // The bearer token already stops a DNS-rebinding page from using the server, and the
            // app's own host is only known at runtime.
            .disable_allowed_hosts(),
    )
});

fn caller(parts: &Parts) -> Result<Caller, ErrorData> {
    parts
        .extensions
        .get::<Caller>()
        .cloned()
        .ok_or_else(|| ErrorData::internal_error("the request has no user", None))
}

fn internal(error: laravel::Error) -> ErrorData {
    tracing::error!(%error, "an MCP tool failed");
    ErrorData::internal_error("Something went wrong on our side. Try again.", None)
}

const fn role(role: Role) -> &'static str {
    match role {
        Role::Owner => "owner",
        Role::Editor => "editor",
    }
}
