//! The MCP server: the tools an assistant uses to work on a user's sites (ADR-032, ADR-033).

use std::sync::LazyLock;

use laravel::axum::http::request::Parts;
use laravel::context::Context;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::{Extension, IntoCallToolResult, ToolCallContext};
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::models::{Role, Site, User};

/// The user whose access token authenticated the request, and the request's context, which the
/// MCP handler adds to it.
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
}

/// A failed tool.
pub enum ToolError {
    /// The arguments were wrong: a tool result, not a protocol error, so the assistant reads the
    /// message and can try again.
    Invalid(&'static str),
    /// Our fault: logged, with a message that doesn't leak our internals.
    Failed(laravel::Error),
}

impl From<laravel::Error> for ToolError {
    fn from(error: laravel::Error) -> Self {
        Self::Failed(error)
    }
}

impl IntoCallToolResult for ToolError {
    fn into_call_tool_result(self) -> Result<CallToolResponse, ErrorData> {
        match self {
            Self::Invalid(message) => Ok(CallToolResult::error(vec![ContentBlock::text(message)]).into()),
            Self::Failed(error) => {
                tracing::error!(%error, "an MCP tool failed");
                Err(ErrorData::internal_error(
                    "Something went wrong on our side. Try again.",
                    None,
                ))
            }
        }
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
    #[schemars(with = "String")]
    pub role: Role,
}

impl SiteSummary {
    /// Every site `user` belongs to, by name.
    pub async fn all_for(user: &User) -> laravel::Result<Vec<Self>> {
        let sites = user
            .sites()
            .joined()
            .query(|sites| sites.order_by(Site::name))
            .get()
            .await?;

        Ok(sites
            .into_iter()
            .map(|site| Self {
                role: site.join.role,
                name: site.name.clone(),
                slug: site.slug.clone(),
            })
            .collect())
    }
}

/// What `create_site` needs.
#[derive(Deserialize, JsonSchema)]
pub struct NewSite {
    /// The site's name, such as the business it's for. Its address is made from it.
    pub name: String,
}

/// Structured tool output has to be an object, so the list sits under a key.
#[derive(Serialize, JsonSchema)]
pub struct Sites {
    pub sites: Vec<SiteSummary>,
}

#[tool_router]
impl Loft {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(description = "List the sites you can work on, with your role on each.")]
    async fn list_sites(&self, Extension(user): Extension<User>) -> Result<Json<Sites>, ToolError> {
        Ok(Json(Sites {
            sites: SiteSummary::all_for(&user).await?,
        }))
    }

    #[tool(description = "Create a site, with you as its owner. Returns it as list_sites does.")]
    async fn create_site(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewSite { name }): Parameters<NewSite>,
    ) -> Result<Json<SiteSummary>, ToolError> {
        let name = name.trim();
        if name.is_empty() {
            return Err(ToolError::Invalid("The site needs a name."));
        }
        if name.chars().count() > 255 {
            return Err(ToolError::Invalid("The name can be at most 255 characters."));
        }

        let site = Site::create_for(&user, name).await?;

        Ok(Json(SiteSummary {
            name: site.name,
            slug: site.slug,
            role: Role::Owner,
        }))
    }
}

#[tool_handler(
    router = self.tool_router,
    name = "loft",
    instructions = "Work on the user's R2C2 websites: their sites, pages and drafts."
)]
impl ServerHandler for Loft {
    /// rmcp runs tools on tasks of its own, which start without Laravel's context, so every tool
    /// runs inside the request's context here, with the caller as an `Extension<User>`.
    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        mut context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let caller = context
            .extensions
            .get::<Parts>()
            .and_then(|parts| parts.extensions.get::<Caller>())
            .cloned()
            .ok_or_else(|| ErrorData::internal_error("the request has no user", None))?;
        context.extensions.insert(caller.user);

        let call = ToolCallContext::new(self, request, context);
        caller.context.scope(self.tool_router.call(call)).await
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
            // Laravel's `TrustHosts` already checks the Host header against `APP_URL` for the whole app.
            .disable_allowed_hosts(),
    )
});
