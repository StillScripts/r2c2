//! The MCP server: the tools an assistant uses to work on a user's sites (ADR-032, ADR-033).

use std::sync::LazyLock;

use laravel::axum::http::request::Parts;
use laravel::context::Context;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::{Extension, IntoCallToolResult, ToolCallContext};
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ServerCapabilities,
    ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::html::{NodeProcess, Problem, check_page, check_theme, components, theme_tokens};
use crate::models::{DraftError, MAX_PATH_LENGTH, Page, Role, Site, SiteSummary, User};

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
    Invalid(String),
    /// Our fault: logged, with a message that doesn't leak our internals.
    Failed(laravel::Error),
}

impl ToolError {
    fn invalid(message: impl Into<String>) -> Self {
        Self::Invalid(message.into())
    }
}

impl From<DraftError> for ToolError {
    fn from(error: DraftError) -> Self {
        Self::invalid(match error {
            DraftError::Problems(problems) => {
                let (errors, warnings) = Problem::by_severity(problems);
                let mut message = format!(
                    "The page wasn't saved. Fix these errors and try again:\n{}",
                    lines(&errors).join("\n")
                );
                if !warnings.is_empty() {
                    message += &format!(
                        "\n\nThese warnings don't block a save:\n{}",
                        lines(&warnings).join("\n")
                    );
                }
                message
            }
            DraftError::BadPath => bad_path(),
            DraftError::PathTaken => "Another page on this site already has that path.".into(),
        })
    }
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

/// What a client tells its assistant when it connects: the house rules and how to work.
pub const INSTRUCTIONS: &str = include_str!("../resources/mcp/instructions.md");

#[derive(Clone)]
pub struct Loft {
    tool_router: ToolRouter<Self>,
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

/// Which site.
#[derive(Deserialize, JsonSchema)]
pub struct SiteRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
}

/// Which page.
#[derive(Deserialize, JsonSchema)]
pub struct PageRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// Where the page is served, such as / or /about.
    pub path: String,
}

/// What `create_page` needs.
#[derive(Deserialize, JsonSchema)]
pub struct NewPage {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// Where the page will be served: / for the home page, or lowercase words joined by
    /// hyphens, such as /about or /services/roofing.
    pub path: String,
    /// The whole page: one HTML document with a <head> holding its <title>.
    pub html: String,
}

/// What `update_page` changes.
#[derive(Deserialize, JsonSchema)]
pub struct PageChanges {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// Where the page is served now.
    pub path: String,
    /// The whole new page, replacing the draft. Keep the data-r2c2-id attributes get_page
    /// returned on the elements you keep.
    pub html: Option<String>,
    /// Where to move the page to.
    pub new_path: Option<String>,
}

/// What `check_page` checks.
#[derive(Deserialize, JsonSchema)]
pub struct PageDraft {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The whole page, as create_page or update_page would take it.
    pub html: String,
}

/// What `update_theme` needs.
#[derive(Deserialize, JsonSchema)]
pub struct NewTheme {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The whole theme: Tailwind CSS v4 input with @theme tokens and @utility component classes.
    pub css: String,
}

/// A site's theme, and what pages can use from it.
#[derive(Serialize, JsonSchema)]
pub struct ThemeDetail {
    /// The theme as Tailwind input. Empty on a new site.
    pub css: String,
    /// The component classes it declares with @utility, such as btn or card.
    pub components: Vec<String>,
    /// The tokens it declares in @theme, such as --color-brand, which make classes like bg-brand.
    pub tokens: Vec<Token>,
}

#[derive(Serialize, JsonSchema)]
pub struct Token {
    pub name: String,
    pub value: String,
}

impl ThemeDetail {
    fn of(css: String) -> Self {
        Self {
            components: components(&css),
            tokens: theme_tokens(&css)
                .into_iter()
                .map(|token| Token {
                    name: token.name,
                    value: token.value,
                })
                .collect(),
            css,
        }
    }
}

/// A page, as `list_pages` gives it.
#[derive(Serialize, JsonSchema)]
pub struct PageSummary {
    pub path: String,
    pub title: String,
    /// Whether a version of the page is published.
    pub live: bool,
}

impl From<&Page> for PageSummary {
    fn from(page: &Page) -> Self {
        Self {
            path: page.path.clone(),
            title: page.title.clone(),
            live: page.live_version_id.is_some(),
        }
    }
}

#[derive(Serialize, JsonSchema)]
pub struct Pages {
    pub pages: Vec<PageSummary>,
}

/// A page and its draft.
#[derive(Serialize, JsonSchema)]
pub struct PageDetail {
    #[serde(flatten)]
    pub summary: PageSummary,
    pub description: Option<String>,
    /// When the draft last changed, in RFC 3339.
    pub updated_at: String,
    /// The draft, with a data-r2c2-id on each element of its body.
    pub html: String,
}

/// A saved page, and what the checks would like changed without requiring it.
#[derive(Serialize, JsonSchema)]
pub struct SavedPage {
    #[serde(flatten)]
    pub summary: PageSummary,
    pub warnings: Vec<String>,
}

/// What the checks found: errors block a save, warnings don't.
#[derive(Serialize, JsonSchema)]
pub struct CheckedPage {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Problems as an assistant reads them: `Line 12: Images need alt text describing them. (img-alt)`.
fn lines(problems: &[Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|problem| format!("{problem} ({})", problem.kind.rule()))
        .collect()
}

/// The caller's site with `slug`. A site they aren't on reads as one that doesn't exist.
async fn site(user: &User, slug: &str) -> Result<Site, ToolError> {
    Site::for_member(user, slug).await?.ok_or_else(|| {
        ToolError::invalid(format!(
            r#"You have no site "{slug}". list_sites gives the ones you can work on."#
        ))
    })
}

fn bad_path() -> String {
    format!(
        "That isn't a page path. Use / or lowercase words joined by hyphens, like /about or /services/roofing, in at most {MAX_PATH_LENGTH} characters."
    )
}

async fn page(site: &Site, input: &str) -> Result<Page, ToolError> {
    let path = Page::parse_path(input).ok_or_else(|| ToolError::invalid(bad_path()))?;
    Page::at(site.id, &path)
        .await?
        .ok_or_else(|| ToolError::invalid(format!("There's no page at {path}. list_pages gives the site's pages.")))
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
            return Err(ToolError::invalid("The site needs a name."));
        }
        if name.chars().count() > 255 {
            return Err(ToolError::invalid("The name can be at most 255 characters."));
        }

        let site = Site::create_for(&user, name).await?;

        Ok(Json(SiteSummary {
            name: site.name,
            slug: site.slug,
            role: Role::Owner,
        }))
    }

    #[tool(
        description = "Get a site's theme: its CSS, the component classes it declares and its tokens. \
                       Read it before writing a page, and build the page from those classes."
    )]
    async fn get_theme(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<ThemeDetail>, ToolError> {
        Ok(Json(ThemeDetail::of(site(&user, &slug).await?.draft_css)))
    }

    #[tool(
        description = "Replace a site's theme with new Tailwind CSS. Owners only. It's checked first, and \
                       refused if it doesn't compile. Pages are checked against the new theme when next saved."
    )]
    async fn update_theme(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewTheme { site: slug, css }): Parameters<NewTheme>,
    ) -> Result<Json<ThemeDetail>, ToolError> {
        let Some(mut site) = Site::for_owner(&user, &slug).await? else {
            site(&user, &slug).await?;
            return Err(ToolError::invalid("Only the site's owner can change its theme."));
        };

        let problems = check_theme(&css, &NodeProcess::configured()).await?;
        if !problems.is_empty() {
            let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
            return Err(ToolError::invalid(format!(
                "The theme wasn't saved. Fix these and try again:\n{}",
                problems.join("\n")
            )));
        }
        site.update().draft_css(&css).await?;

        Ok(Json(ThemeDetail::of(css)))
    }

    #[tool(description = "List a site's pages, by path.")]
    async fn list_pages(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<Pages>, ToolError> {
        let site = site(&user, &slug).await?;
        let pages = Page::query()
            .filter(Page::site_id.eq(site.id))
            .order_by(Page::path)
            .get()
            .await?;

        Ok(Json(Pages {
            pages: pages.iter().map(PageSummary::from).collect(),
        }))
    }

    #[tool(description = "Get a page's draft HTML, with the data-r2c2-id on each element that update_page keeps.")]
    async fn get_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageRef { site: slug, path }): Parameters<PageRef>,
    ) -> Result<Json<PageDetail>, ToolError> {
        let page = page(&site(&user, &slug).await?, &path).await?;

        Ok(Json(PageDetail {
            summary: PageSummary::from(&page),
            updated_at: page.updated_at.to_string(),
            description: page.description,
            html: page.draft_html,
        }))
    }

    #[tool(
        description = "Create a page from a whole HTML document. The page is checked first: an error refuses it, \
                       and warnings come back with the saved page. It's a draft until published."
    )]
    async fn create_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewPage { site: slug, path, html }): Parameters<NewPage>,
    ) -> Result<Json<SavedPage>, ToolError> {
        let site = site(&user, &slug).await?;

        let (page, warnings) = Page::create_draft(&site, &path, &html, &NodeProcess::configured()).await??;

        Ok(Json(SavedPage {
            summary: PageSummary::from(&page),
            warnings: lines(&warnings),
        }))
    }

    #[tool(
        description = "Replace a page's draft with a whole new HTML document, move it to a new path, or both. \
                       The HTML is checked as create_page checks it."
    )]
    async fn update_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageChanges {
            site: slug,
            path: input,
            html,
            new_path,
        }): Parameters<PageChanges>,
    ) -> Result<Json<SavedPage>, ToolError> {
        if html.is_none() && new_path.is_none() {
            return Err(ToolError::invalid("Give the page new html, a new_path, or both."));
        }
        let site = site(&user, &slug).await?;
        let mut page = page(&site, &input).await?;

        let warnings = page
            .save_draft(
                &site.draft_css,
                html.as_deref(),
                new_path.as_deref(),
                &NodeProcess::configured(),
            )
            .await??;

        Ok(Json(SavedPage {
            summary: PageSummary::from(&page),
            warnings: lines(&warnings),
        }))
    }

    #[tool(
        description = "Check a whole HTML document against the site's house rules and theme without saving it. \
                       Errors would refuse a save; warnings wouldn't."
    )]
    async fn check_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageDraft { site: slug, html }): Parameters<PageDraft>,
    ) -> Result<Json<CheckedPage>, ToolError> {
        let site = site(&user, &slug).await?;

        let problems = match check_page(&html, &site.draft_css, &NodeProcess::configured()).await? {
            Ok(checked) => checked.warnings,
            Err(problems) => problems,
        };
        let (errors, warnings) = Problem::by_severity(problems);

        Ok(Json(CheckedPage {
            errors: lines(&errors),
            warnings: lines(&warnings),
        }))
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for Loft {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("loft", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS.to_string())
    }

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
