//! The MCP server: the tools an assistant uses to work on a user's sites (ADR-032, ADR-033).

use std::sync::LazyLock;

use laravel::auth::Ability;
use laravel::axum::http::request::Parts;
use laravel::context::Context;
use laravel::model::Joined;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::tool::{Extension, IntoCallToolResult, ToolCallContext};
use rmcp::handler::server::wrapper::{Json, Parameters};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, ErrorCode, GetSkillRequestParams,
    GetSkillResult, Implementation, ListResourcesResult, ListSkillsResult, PaginatedRequestParams,
    ReadResourceRequestParams, ReadResourceResponse, ServerCapabilities, ServerConfig,
};
use rmcp::service::RequestContext;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use rmcp::{ErrorData, RoleServer, ServerHandler, tool, tool_handler, tool_router};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::domains::{DomainError, DomainSummary, dns_records, is_root_domain, registrable_domain, root_ip};
use crate::guides::{self, Guide};
use crate::html::{PipelineWorker, Problem, ThemeToken, check_draft, components, theme_tokens};
use crate::media::{self, MediaError};
use crate::models::{
    Domain, DraftError, MAX_NAME_LENGTH, MAX_PART_NAME_LENGTH, MAX_PATH_LENGTH, Media, MediaSummary, MemberError,
    Membership, Page, PageSummary, Part, PartDraftError, PartReleaseSummary, PartSummary, PartUse, ReleaseSummary,
    Role, Site, SiteAccess, SitePolicy, SiteSummary, User,
};
use crate::publishing::{self, PartError, PublishError, PublishedPart};

/// The user whose access token authenticated the request, the request's context, and its ID, which
/// the MCP handler adds to it.
#[derive(Clone)]
pub struct Caller {
    user: User,
    context: Context,
    request_id: Option<String>,
}

impl Caller {
    pub fn new(user: User, request_id: Option<String>) -> laravel::Result<Self> {
        let context =
            Context::current().ok_or_else(|| laravel::Error::msg("MCP requests run inside the application"))?;

        Ok(Self {
            user,
            context,
            request_id,
        })
    }
}

/// A failed tool.
pub enum ToolError {
    /// The arguments were wrong: a tool result, not a protocol error, so the assistant reads the
    /// message and can try again.
    Invalid(String),
    /// Our fault: logged, with a message that doesn't leak our internals. `call_tool` adds the
    /// request's ID, which the log line carries too, so a report can be matched to it.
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
            DraftError::Problems(problems) => not_saved("page", problems),
            DraftError::BadPath => bad_path(),
            DraftError::PathTaken => "Another page on this site already has that path.".into(),
            DraftError::PathStillLive => {
                "Another page on this site moved away from that path but is still live there until it's next published. Publish that page first.".into()
            }
        })
    }
}

impl From<PublishError> for ToolError {
    fn from(error: PublishError) -> Self {
        Self::invalid(match error {
            PublishError::Problems(problems) => draft_errors("The page wasn't published", "publish", problems),
            PublishError::FormClash { form, path } => format!(
                r#"The page wasn't published: the live page at {path} has a form called "{form}" with different fields. Give the forms the same fields, or a different name."#
            ),
            PublishError::NoVersion => "There's no such version of this page. get_page_history lists them.".into(),
            PublishError::AlreadyLive => "That version is already live.".into(),
            PublishError::NotLive => "The page isn't published.".into(),
            PublishError::Busy => BUSY.into(),
        })
    }
}

impl From<PartDraftError> for ToolError {
    fn from(error: PartDraftError) -> Self {
        Self::invalid(match error {
            PartDraftError::BadName => format!(
                "A part's name is lowercase letters, numbers and hyphens, like header, in at most {MAX_PART_NAME_LENGTH} characters."
            ),
            PartDraftError::Problems(problems) => not_saved("part", problems),
        })
    }
}

impl From<PartError> for ToolError {
    fn from(error: PartError) -> Self {
        Self::invalid(match error {
            PartError::Pages(pages) => {
                let pages: Vec<String> = pages
                    .into_iter()
                    .map(|(path, error)| match error {
                        PublishError::Problems(problems) => {
                            format!("{path}:\n{}", error_lines(problems))
                        }
                        error => format!("{path}: {error}"),
                    })
                    .collect();
                format!(
                    "Nothing changed: these live pages can't be published with that part. Line numbers without a \
                     part are in the page as it was last published. If the pages and the part have to change \
                     together, save the new version as a part with another name, move the pages to it one at a time, \
                     then delete this one.\n\n{}",
                    pages.join("\n\n")
                )
            }
            PartError::NoVersion => "There's no such version of this part. get_part lists them.".into(),
            PartError::AlreadyLive => "That's already what's live.".into(),
            PartError::Busy => BUSY.into(),
        })
    }
}

impl From<MediaError> for ToolError {
    fn from(error: MediaError) -> Self {
        Self::invalid(error.to_string())
    }
}

impl From<MemberError> for ToolError {
    fn from(error: MemberError) -> Self {
        Self::invalid(error.to_string())
    }
}

impl From<DomainError> for ToolError {
    fn from(error: DomainError) -> Self {
        Self::invalid(match error {
            DomainError::NoSuchDomain(_) => format!("{error} list_domains lists them."),
            _ => error.to_string(),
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

/// A site's new name.
#[derive(Deserialize, JsonSchema)]
pub struct NewName {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The new name. The site's slug and address stay the same.
    pub name: String,
}

/// Someone on a site.
#[derive(Deserialize, JsonSchema)]
pub struct MemberRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The email of their account.
    pub email: String,
}

/// Someone on a site, and the role to give them.
#[derive(Deserialize, JsonSchema)]
pub struct MemberRole {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The email of their account.
    pub email: String,
    /// owner (manages the name, the theme, launching and members) or editor (works on pages).
    /// Editor when left out.
    pub role: Option<Role>,
}

/// A member of a site.
#[derive(Serialize, JsonSchema)]
pub struct Member {
    pub name: String,
    pub email: String,
    pub role: Role,
}

impl Member {
    fn new(user: User, role: Role) -> Self {
        Self {
            name: user.name,
            email: user.email,
            role,
        }
    }
}

#[derive(Serialize, JsonSchema)]
pub struct Members {
    pub members: Vec<Member>,
}

#[derive(Serialize, JsonSchema)]
pub struct Removed {
    pub removed: bool,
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

/// Whether a site is public.
#[derive(Deserialize, JsonSchema)]
pub struct Launch {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// True to launch the site, false to show the coming-soon page again.
    pub launched: bool,
}

/// A site's launch state, and where it's served.
#[derive(Serialize, JsonSchema)]
pub struct Launched {
    pub launched: bool,
    /// Where the site is served: its primary domain, or else its own address. Its pages show
    /// there within about a minute.
    pub url: String,
}

/// Which of a site's domains.
#[derive(Deserialize, JsonSchema)]
pub struct DomainRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The domain's hostname, like www.example.com.
    pub hostname: String,
}

#[derive(Serialize, JsonSchema)]
pub struct Domains {
    /// Where the site is served now.
    pub url: String,
    pub domains: Vec<DomainSummary>,
}

#[derive(Serialize, JsonSchema)]
pub struct AddedDomain {
    pub domain: DomainSummary,
    /// What the owner does next, to pass on to them.
    pub next_steps: String,
}

/// Which version to put back.
#[derive(Deserialize, JsonSchema)]
pub struct RollbackTarget {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// Where the page is served, such as / or /about.
    pub path: String,
    /// The version's hash, from get_page_history. Leave it out for the version live before the
    /// current one.
    pub version: Option<String>,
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

/// What pages can use from a site's theme.
#[derive(Serialize, JsonSchema)]
pub struct ThemeClasses {
    /// The component classes it declares with @utility, such as btn or card.
    pub components: Vec<String>,
    /// The tokens it declares in @theme, such as --color-brand, which make classes like bg-brand.
    pub tokens: Vec<ThemeToken>,
}

impl ThemeClasses {
    fn of(css: &str) -> Self {
        Self {
            components: components(css),
            tokens: theme_tokens(css),
        }
    }
}

/// A site's theme, and what pages can use from it.
#[derive(Serialize, JsonSchema)]
pub struct ThemeDetail {
    /// The theme as Tailwind input. Empty on a new site.
    pub css: String,
    #[serde(flatten)]
    pub classes: ThemeClasses,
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

/// What `request_upload` needs.
#[derive(Deserialize, JsonSchema)]
pub struct UploadRequest {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The file's name, such as harbour.webp, for people to recognise it by.
    pub name: String,
}

/// An upload to add once its file is sent.
#[derive(Deserialize, JsonSchema)]
pub struct UploadRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The upload's id, as request_upload gave it.
    pub upload: u64,
}

/// An image in a site's library.
#[derive(Deserialize, JsonSchema)]
pub struct MediaRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The image's url, as list_media gives it: /assets/<hash>.<ext>.
    pub url: String,
}

/// A public image to fetch.
#[derive(Deserialize, JsonSchema)]
pub struct ImageImport {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// An https URL that serves the image itself, not a page that shows it.
    pub url: String,
    /// A name to show for it. The last part of the URL's path when left out.
    pub name: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct GuideList {
    pub guides: &'static [Guide],
}

/// A guide.
#[derive(Deserialize, JsonSchema)]
pub struct GuideRef {
    /// The guide's name, as list_guides gives it.
    pub name: String,
}

#[derive(Serialize, JsonSchema)]
pub struct MediaList {
    pub media: Vec<MediaSummary>,
}

/// A signed link to send one image to.
#[derive(Serialize, JsonSchema)]
pub struct SignedUpload {
    /// Give this to finish_upload once the file is sent.
    pub upload: u64,
    pub method: String,
    pub url: String,
    /// Send these exactly: the signature covers them.
    pub headers: Vec<(String, String)>,
    /// The upload as a shell command: replace FILE with the image's path.
    pub curl: String,
    /// When the link stops working.
    pub expires_at: String,
}

/// A link to a page's draft as it would look published.
#[derive(Serialize, JsonSchema)]
pub struct DraftPreview {
    /// Public to anyone with it, never indexed, and unchanged by later edits: preview again for a
    /// new link.
    pub url: String,
    /// The rendered draft's hash: the same draft gives the same link.
    pub hash: String,
    pub warnings: Vec<String>,
    /// Shared parts the preview shows with changes that aren't live. publish_page leaves them as
    /// they are; publish_part puts them live on every page that uses them.
    pub unpublished_parts: Vec<String>,
}

/// A page that has gone live, and the version now live.
#[derive(Serialize, JsonSchema)]
pub struct LivePage {
    #[serde(flatten)]
    pub summary: PageSummary,
    /// The live version's hash, as get_page_history lists it.
    pub version: String,
    pub warnings: Vec<String>,
}

/// Which shared part.
#[derive(Deserialize, JsonSchema)]
pub struct PartRef {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The part's name, such as header.
    pub name: String,
}

/// What `save_part` needs.
#[derive(Deserialize, JsonSchema)]
pub struct NewPart {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// Lowercase letters, numbers and hyphens, such as header. Pages place the part with
    /// <site-part name="header"></site-part>.
    pub name: String,
    /// The whole part: HTML for the page's body, such as one <header> element, with every tag
    /// closed. When changing a part, keep the data-r2c2-id attributes get_part returned on the
    /// elements you keep.
    pub html: String,
}

/// Which version of a part to put back.
#[derive(Deserialize, JsonSchema)]
pub struct PartRollback {
    /// The site's slug, as list_sites gives it.
    pub site: String,
    /// The part's name, such as header.
    pub name: String,
    /// The version's hash, from get_part. Leave it out for the version live before the current
    /// one.
    pub version: Option<String>,
}

#[derive(Serialize, JsonSchema)]
pub struct PartList {
    pub parts: Vec<PartSummary>,
}

/// A shared part, its draft and its history.
#[derive(Serialize, JsonSchema)]
pub struct PartDetail {
    #[serde(flatten)]
    pub summary: PartSummary,
    /// The paths of pages whose drafts use it.
    pub in_drafts_of: Vec<String>,
    /// The draft, with a data-r2c2-id on each element.
    pub html: String,
    /// What's live, when that differs from the draft.
    pub live_html: Option<String>,
    /// Each time it went live, newest first.
    pub releases: Vec<PartReleaseSummary>,
}

/// A saved part, and what the checks would like changed without requiring it.
#[derive(Serialize, JsonSchema)]
pub struct SavedPart {
    #[serde(flatten)]
    pub summary: PartSummary,
    pub warnings: Vec<String>,
}

/// A part that has gone live, on every page in live_on.
#[derive(Serialize, JsonSchema)]
pub struct LivePart {
    #[serde(flatten)]
    pub summary: PartSummary,
    /// The live version's hash, as get_part lists it.
    pub version: String,
    pub warnings: Vec<String>,
}

impl LivePart {
    fn new(PublishedPart { part, pages }: PublishedPart) -> Self {
        let live_on = pages.iter().map(|(path, _)| path.clone()).collect();
        let mut warnings: Vec<String> = Vec::new();
        for (path, problems) in pages {
            for (problem, line) in problems.iter().zip(lines(&problems)) {
                let warning = if problem.part.is_some() {
                    line
                } else {
                    format!("{path}: {line}")
                };
                // Every page repeats the warnings about a part.
                if !warnings.contains(&warning) {
                    warnings.push(warning);
                }
            }
        }
        Self {
            summary: PartSummary::new(&part, live_on),
            version: part
                .live_version
                .as_ref()
                .map(|live| live.hash.clone())
                .unwrap_or_default(),
            warnings,
        }
    }
}

#[derive(Serialize, JsonSchema)]
pub struct History {
    /// Newest first.
    pub releases: Vec<ReleaseSummary>,
}

/// What the checks found: errors block a save, warnings don't.
#[derive(Serialize, JsonSchema)]
pub struct CheckedPage {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

const BUSY: &str = "Nothing was published: the site kept changing while this was being prepared. Try again.";

/// Why a draft of a `what` wasn't saved.
fn not_saved(what: &str, problems: Vec<Problem>) -> String {
    let (errors, warnings) = Problem::by_severity(problems);
    let mut message = format!(
        "The {what} wasn't saved. Fix these errors and try again:\n{}",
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

/// Why a saved draft couldn't be rendered, starting with `outcome`, and how to retry `action`.
fn draft_errors(outcome: &str, action: &str, problems: Vec<Problem>) -> String {
    let (errors, _) = Problem::by_severity(problems);
    let fix = if errors.iter().any(|problem| problem.part.is_some()) {
        "Fix these errors, in the draft with update_page or in a part with save_part and publish_part,"
    } else {
        "Fix these errors in the draft with update_page,"
    };
    format!("{outcome}. {fix} then {action} again:\n{}", lines(&errors).join("\n"))
}

/// The errors among `problems`, a line each.
fn error_lines(problems: Vec<Problem>) -> String {
    lines(&Problem::by_severity(problems).0).join("\n")
}

/// Problems as an assistant reads them: `Line 12: Images need alt text describing them. (img-alt)`.
fn lines(problems: &[Problem]) -> Vec<String> {
    problems
        .iter()
        .map(|problem| format!("{problem} ({})", problem.kind.rule()))
        .collect()
}

/// The caller's site with `slug`, if `ability` allows them. A site they aren't on reads as one
/// that doesn't exist; a role that isn't allowed gets `refusal`.
async fn site_for<M>(
    user: &User,
    slug: &str,
    ability: impl for<'a> Ability<User, &'a Site, M>,
    refusal: &str,
) -> Result<Joined<Site, Membership>, ToolError> {
    match Site::authorized(user, slug, ability).await? {
        SiteAccess::Allowed(site) => Ok(*site),
        SiteAccess::NotFound => Err(ToolError::invalid(format!(
            r#"You have no site "{slug}". list_sites gives the ones you can work on."#
        ))),
        SiteAccess::Forbidden => Err(ToolError::invalid(refusal)),
    }
}

/// `site_for` an ability every member has.
async fn site<M>(
    user: &User,
    slug: &str,
    ability: impl for<'a> Ability<User, &'a Site, M>,
) -> Result<Joined<Site, Membership>, ToolError> {
    site_for(user, slug, ability, "Your role on this site doesn't allow that.").await
}

fn site_name(name: &str) -> Result<&str, ToolError> {
    Site::valid_name(name)
        .ok_or_else(|| ToolError::invalid(format!("A site needs a name of 1 to {MAX_NAME_LENGTH} characters.")))
}

/// The account of a member with `email`: no account means they aren't one.
async fn member(email: &str) -> Result<User, ToolError> {
    User::by_email(email)
        .await?
        .ok_or_else(|| MemberError::NotMember.into())
}

async fn domains(site: &Site) -> laravel::Result<Domains> {
    let primary = site.served_hostname().await?;
    Ok(Domains {
        url: format!("https://{primary}"),
        domains: site.domain_summaries(&primary).await?,
    })
}

/// What to tell the owner after adding `domain`, whose site is served from `primary`.
fn next_steps(domain: &Domain, primary: &str) -> String {
    let hostname = &domain.hostname;
    let root = is_root_domain(hostname);
    let checked = if root {
        root_ip().is_some()
    } else {
        domain.cloudflare_id.is_some()
    };
    let Some(record) = dns_records(hostname).into_iter().next().filter(|_| checked) else {
        return format!(
            "This server can't check {hostname}, so verify it with `laravel domain:verify {hostname}` on the server."
        );
    };
    let registrable = registrable_domain(hostname).unwrap_or(hostname);
    let target = record.target;

    let (steps, ca) = if root {
        (
            format!(
                "At the DNS provider for {hostname}, add an A record for {hostname} itself (often written @) \
                 pointing to {target}, and remove any other A, AAAA, ALIAS or CNAME records for {hostname}. Lofty \
                 redirects {hostname} to the site's primary domain, now {primary}. A root domain can't be the \
                 primary domain itself: to use {hostname}, also add www.{hostname} and make that the primary \
                 domain once it's verified."
            ),
            r#"0 issue "letsencrypt.org""#,
        )
    } else {
        (
            format!(
                "At the DNS provider for {registrable}, add a CNAME record named {hostname} pointing to {target}. \
                 Once it's verified, {hostname} redirects to the site's primary domain, now {primary}, until \
                 set_primary_domain moves the site there."
            ),
            r#"0 issue "pki.goog", 0 issue "letsencrypt.org" and 0 issue "ssl.com""#,
        )
    };
    format!(
        "{steps} If {registrable} has CAA records, they have to allow the certificate authority: add {ca}. Lofty \
         checks the record every minute and verifies the domain once it works and its certificate is issued, \
         usually within minutes. list_domains shows its progress and any problem to fix."
    )
}

/// `value` as one single-quoted shell word.
fn shell_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', r"'\''"))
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

/// `site`'s part called `name`, with its live version loaded.
async fn part(site: &Site, name: &str) -> Result<Part, ToolError> {
    let mut part = Part::named(site.id, name).await?.ok_or_else(|| {
        ToolError::invalid(format!(
            r#"There's no part named "{name}". list_parts gives the site's parts."#
        ))
    })?;
    part.load(Part::live_version).await?;
    Ok(part)
}

#[tool_router]
impl Loft {
    fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        description = "List the guides to building a page's sections, a site's theme and its shared parts, and \
                       when to use each. If your client offers these guides as skills, use those instead.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_guides(&self) -> Json<GuideList> {
        Json(GuideList { guides: guides::all() })
    }

    #[tool(
        description = "Read a guide before starting on what it covers: a section of a page (what to ask the \
                       owner, what makes it work and how it changes with the business), a site's theme or its \
                       shared parts.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn get_guide(&self, Parameters(GuideRef { name }): Parameters<GuideRef>) -> Result<String, ToolError> {
        let guide = guides::all().iter().find(|guide| guide.name == name).ok_or_else(|| {
            let names: Vec<&str> = guides::all().iter().map(|guide| guide.name).collect();
            ToolError::invalid(format!(
                r#"There's no guide named "{name}". There are: {}."#,
                names.join(", ")
            ))
        })?;

        Ok(guide.body.to_owned())
    }

    #[tool(
        description = "List the sites you can work on, with your role on each.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_sites(&self, Extension(user): Extension<User>) -> Result<Json<Sites>, ToolError> {
        Ok(Json(Sites {
            sites: SiteSummary::all_for(&user).await?,
        }))
    }

    #[tool(
        description = "Create a site, with you as its owner. It shows a coming-soon page until launch_site. \
                       Returns it as list_sites does.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = true)
    )]
    async fn create_site(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewSite { name }): Parameters<NewSite>,
    ) -> Result<Json<SiteSummary>, ToolError> {
        let name = site_name(&name)?;

        let site = Site::create_for(&user, name, Some(&user)).await?;

        Ok(Json(SiteSummary {
            name: site.name,
            slug: site.slug,
            role: Role::Owner,
        }))
    }

    #[tool(
        description = "Get a site's theme: its CSS, the component classes it declares and its tokens. \
                       Read it before writing a page, and build the page from those classes.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn get_theme(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<ThemeDetail>, ToolError> {
        let css = site(&user, &slug, SitePolicy::view).await?.model.draft_css;

        Ok(Json(ThemeDetail {
            classes: ThemeClasses::of(&css),
            css,
        }))
    }

    #[tool(
        description = "Replace a site's theme with new Tailwind CSS. Owners only. It's checked first, and \
                       refused if it doesn't compile. Pages are checked against the new theme when next saved, \
                       and get it when next published. Read the site-theme guide first. Returns its component \
                       classes and tokens, not the CSS sent.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
    )]
    async fn update_theme(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewTheme { site: slug, css }): Parameters<NewTheme>,
    ) -> Result<Json<ThemeClasses>, ToolError> {
        let mut site = site_for(
            &user,
            &slug,
            SitePolicy::update,
            "Only the site's owners can change its theme.",
        )
        .await?
        .model;

        if let Err(problems) = site.save_theme(&css, &PipelineWorker::configured()).await? {
            let problems: Vec<String> = problems.iter().map(ToString::to_string).collect();
            return Err(ToolError::invalid(format!(
                "The theme wasn't saved. Fix these and try again:\n{}",
                problems.join("\n")
            )));
        }

        Ok(Json(ThemeClasses::of(&css)))
    }

    #[tool(
        description = "Launch a site, so its published pages are public at its address, or set launched to \
                       false to show the coming-soon page again. Owners only. Launch only when the user asks.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn launch_site(
        &self,
        Extension(user): Extension<User>,
        Parameters(Launch { site: slug, launched }): Parameters<Launch>,
    ) -> Result<Json<Launched>, ToolError> {
        let mut site = site_for(
            &user,
            &slug,
            SitePolicy::update,
            "Only the site's owners can launch it.",
        )
        .await?
        .model;

        site.launch(launched).await?;

        Ok(Json(Launched {
            launched: site.launched_at.is_some(),
            url: format!("https://{}", site.served_hostname().await?),
        }))
    }

    #[tool(
        description = "List a site's domains: its own lofty.page address and any domains of its own, with the one \
                       that serves the site, and the DNS record and any problem for each pending one.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_domains(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<Domains>, ToolError> {
        let site = site(&user, &slug, SitePolicy::view).await?.model;

        Ok(Json(domains(&site).await?))
    }

    #[tool(
        description = "Add a domain the site's owner owns, like www.example.com, so the site can move there. \
                       Owners only. Returns the DNS records they add at their DNS provider and what to do next. \
                       Lofty verifies the domain once those records work. Adding it doesn't move the site: once \
                       it's verified, set_primary_domain does. A root domain like example.com only ever \
                       redirects, so to use one, add www.example.com too and make that primary.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = true)
    )]
    async fn add_domain(
        &self,
        Extension(user): Extension<User>,
        Parameters(DomainRef { site: slug, hostname }): Parameters<DomainRef>,
    ) -> Result<Json<AddedDomain>, ToolError> {
        let site = site_for(
            &user,
            &slug,
            SitePolicy::manage_domains,
            "Only the site's owners can add domains.",
        )
        .await?
        .model;

        let domain = site.add_domain(&hostname, Some(&user)).await??;
        let primary = site.served_hostname().await?;

        Ok(Json(AddedDomain {
            next_steps: next_steps(&domain, &primary),
            domain: DomainSummary::of(&domain, &site, &primary),
        }))
    }

    #[tool(
        description = "Serve a site from one of its verified domains, other than a root domain like example.com, \
                       which only redirects. Every other domain, its lofty.page address included, then redirects there. Give its lofty.page address to move it back. Owners only. \
                       Do this only when the user asks. A page's canonical link names the primary domain it \
                       was published under, so offer to publish the live pages again afterwards.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn set_primary_domain(
        &self,
        Extension(user): Extension<User>,
        Parameters(DomainRef { site: slug, hostname }): Parameters<DomainRef>,
    ) -> Result<Json<Domains>, ToolError> {
        let mut site = site_for(
            &user,
            &slug,
            SitePolicy::manage_domains,
            "Only the site's owners can choose its primary domain.",
        )
        .await?
        .model;

        site.make_primary(&hostname, Some(&user)).await??;

        Ok(Json(domains(&site).await?))
    }

    #[tool(
        description = "Take a domain off a site. Owners only. If it was the primary domain, the site goes back to \
                       its lofty.page address, which can't be removed.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn remove_domain(
        &self,
        Extension(user): Extension<User>,
        Parameters(DomainRef { site: slug, hostname }): Parameters<DomainRef>,
    ) -> Result<Json<Domains>, ToolError> {
        let site = site_for(
            &user,
            &slug,
            SitePolicy::manage_domains,
            "Only the site's owners can remove domains.",
        )
        .await?
        .model;

        site.remove_domain(&hostname, Some(&user)).await??;

        Ok(Json(domains(&Site::find_or_fail(site.id).await?).await?))
    }

    #[tool(
        description = "Rename a site. Owners only. Its slug and address stay the same.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
    )]
    async fn rename_site(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewName { site: slug, name }): Parameters<NewName>,
    ) -> Result<Json<SiteSummary>, ToolError> {
        let name = site_name(&name)?;
        let mut site = site_for(
            &user,
            &slug,
            SitePolicy::update,
            "Only the site's owners can rename it.",
        )
        .await?;

        site.model.rename(name, Some(&user)).await?;

        Ok(Json(SiteSummary::from(&site)))
    }

    #[tool(
        description = "List the people on a site, with each one's role.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_members(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<Members>, ToolError> {
        let site = site(&user, &slug, SitePolicy::view).await?;

        let members = site
            .members()
            .await?
            .into_iter()
            .map(|member| Member::new(member.model, member.join.role))
            .collect();

        Ok(Json(Members { members }))
    }

    #[tool(
        description = "Add someone to a site by the email of their account, as an editor unless you say owner. \
                       Owners only. They need an account first: ask them to sign up.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = false)
    )]
    async fn add_member(
        &self,
        Extension(user): Extension<User>,
        Parameters(MemberRole {
            site: slug,
            email,
            role,
        }): Parameters<MemberRole>,
    ) -> Result<Json<Member>, ToolError> {
        let site = site_for(
            &user,
            &slug,
            SitePolicy::manage_members,
            "Only the site's owners can add people.",
        )
        .await?;
        let member = User::by_email(&email).await?.ok_or_else(|| {
            ToolError::invalid("There's no account for that email. Ask them to sign up first, then add them.")
        })?;

        let role = site
            .add_member(&member, role.unwrap_or(Role::Editor), Some(&user))
            .await??;

        Ok(Json(Member::new(member, role)))
    }

    #[tool(
        description = "Change someone's role on a site. Owners only. A site always keeps at least one owner.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
    )]
    async fn change_member_role(
        &self,
        Extension(user): Extension<User>,
        Parameters(MemberRole {
            site: slug,
            email,
            role,
        }): Parameters<MemberRole>,
    ) -> Result<Json<Member>, ToolError> {
        let site = site_for(
            &user,
            &slug,
            SitePolicy::manage_members,
            "Only the site's owners can change roles.",
        )
        .await?;
        let member = member(&email).await?;
        let role = role.unwrap_or(Role::Editor);

        site.change_role(&member, role, Some(&user)).await??;

        Ok(Json(Member::new(member, role)))
    }

    #[tool(
        description = "Take someone off a site. Owners only. A site's last owner can't be removed.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
    )]
    async fn remove_member(
        &self,
        Extension(user): Extension<User>,
        Parameters(MemberRef { site: slug, email }): Parameters<MemberRef>,
    ) -> Result<Json<Removed>, ToolError> {
        let site = site_for(
            &user,
            &slug,
            SitePolicy::manage_members,
            "Only the site's owners can remove people.",
        )
        .await?;
        let member = member(&email).await?;

        site.remove_member(&member, Some(&user)).await??;

        Ok(Json(Removed { removed: true }))
    }

    #[tool(
        description = "List a site's pages, by path.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_pages(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<Pages>, ToolError> {
        Ok(Json(Pages {
            pages: PageSummary::all_for(&site(&user, &slug, SitePolicy::view).await?.model).await?,
        }))
    }

    #[tool(
        description = "Get a page's draft HTML, with the data-r2c2-id on each element that update_page keeps. \
                       When unpublished_changes is true, visitors don't see this draft but the version last \
                       published. A shared part shows as its <site-part> tag: get_part has its HTML.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn get_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageRef { site: slug, path }): Parameters<PageRef>,
    ) -> Result<Json<PageDetail>, ToolError> {
        let page = page(&site(&user, &slug, SitePolicy::view).await?.model, &path).await?;

        Ok(Json(PageDetail {
            summary: PageSummary::of(&page).await?,
            description: page.description,
            html: page.draft_html,
        }))
    }

    #[tool(
        description = "Create a page from a whole HTML document. The page is checked first: an error refuses it, \
                       and warnings come back with the saved page. It's a draft until published.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = false)
    )]
    async fn create_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewPage { site: slug, path, html }): Parameters<NewPage>,
    ) -> Result<Json<SavedPage>, ToolError> {
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;

        let (page, warnings) = Page::create_draft(&site, &path, &html, &PipelineWorker::configured()).await??;

        Ok(Json(SavedPage {
            summary: PageSummary::of(&page).await?,
            warnings: lines(&warnings),
        }))
    }

    #[tool(
        description = "Replace a page's draft with a whole new HTML document, move it to a new path, or both. \
                       The HTML is checked as create_page checks it. Change only what the user asked for, and \
                       send the rest as get_page gave it. A moved page is still served at its old path until \
                       it's next published.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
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
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;
        let mut page = page(&site, &input).await?;

        let warnings = page
            .save_draft(
                &site.draft_css,
                html.as_deref(),
                new_path.as_deref(),
                &PipelineWorker::configured(),
            )
            .await??;

        Ok(Json(SavedPage {
            summary: PageSummary::of(&page).await?,
            warnings: lines(&warnings),
        }))
    }

    #[tool(
        description = "Publish a page's draft, so it's served at its path. The draft is checked again, and an \
                       error refuses it. So does a form with the same name as one on another live page but \
                       different fields. It shows at the site's address within about a minute, once the site is \
                       launched. Publish only when the user has asked for it or agreed to it.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn publish_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageRef { site: slug, path }): Parameters<PageRef>,
    ) -> Result<Json<LivePage>, ToolError> {
        let site = site(&user, &slug, SitePolicy::publish).await?;
        let mut page = page(&site, &path).await?;

        let published = publishing::publish(&site, &mut page, &user, &PipelineWorker::configured()).await??;

        Ok(Json(LivePage {
            summary: PageSummary::of(&page).await?,
            version: published.version.hash,
            warnings: lines(&published.warnings),
        }))
    }

    #[tool(
        description = "Render a page's saved draft as it would look published and return a link to it on the \
                       site's own domain, so the user can see it before it goes live. Anyone with the link can \
                       open it; search engines don't index it. It works before the site launches.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = true)
    )]
    async fn preview_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageRef { site: slug, path }): Parameters<PageRef>,
    ) -> Result<Json<DraftPreview>, ToolError> {
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;
        let page = page(&site, &path).await?;

        let preview = publishing::preview(&site, &page, &PipelineWorker::configured())
            .await?
            .map_err(|problems| {
                ToolError::invalid(draft_errors("The draft can't be previewed", "preview", problems))
            })?;

        Ok(Json(DraftPreview {
            url: preview.url,
            hash: preview.hash,
            warnings: lines(&preview.warnings),
            unpublished_parts: preview.unpublished_parts,
        }))
    }

    #[tool(
        description = "Put an earlier published version of a page live again, at the page's current path. \
                       The draft is left as it is. A page that uses shared parts gets its earlier content \
                       with the parts and theme as they are now.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn rollback_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(RollbackTarget {
            site: slug,
            path,
            version,
        }): Parameters<RollbackTarget>,
    ) -> Result<Json<LivePage>, ToolError> {
        let site = site(&user, &slug, SitePolicy::publish).await?;
        let mut page = page(&site, &path).await?;

        let published = publishing::rollback(
            &site,
            &mut page,
            version.as_deref(),
            &user,
            &PipelineWorker::configured(),
        )
        .await?
        .map_err(|error| match error {
            PublishError::Problems(problems) => ToolError::invalid(format!(
                "That version can't go live with the site's parts, theme and images as they are now:\n{}",
                error_lines(problems)
            )),
            error => error.into(),
        })?;

        Ok(Json(LivePage {
            summary: PageSummary::of(&page).await?,
            version: published.version.hash,
            warnings: lines(&published.warnings),
        }))
    }

    #[tool(
        description = "Take a published page offline. Its draft and history stay, so it can be published again.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn unpublish_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageRef { site: slug, path }): Parameters<PageRef>,
    ) -> Result<Json<PageSummary>, ToolError> {
        let mut page = page(&site(&user, &slug, SitePolicy::publish).await?.model, &path).await?;

        publishing::unpublish(&mut page, &user).await??;

        Ok(Json(PageSummary::of(&page).await?))
    }

    #[tool(
        description = "List the times a page went live or offline, newest first, with each version's hash for \
                       rollback_page.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn get_page_history(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageRef { site: slug, path }): Parameters<PageRef>,
    ) -> Result<Json<History>, ToolError> {
        let page = page(&site(&user, &slug, SitePolicy::view).await?.model, &path).await?;

        Ok(Json(History {
            releases: ReleaseSummary::all_for(&page).await?,
        }))
    }

    #[tool(
        description = "List a site's shared parts, such as its header, with the live pages that use each.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_parts(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<PartList>, ToolError> {
        Ok(Json(PartList {
            parts: PartSummary::all_for(&site(&user, &slug, SitePolicy::view).await?.model).await?,
        }))
    }

    #[tool(
        description = "Get a shared part's draft HTML, what's live when that differs, the pages that use it, and \
                       each version's hash for rollback_part.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn get_part(
        &self,
        Extension(user): Extension<User>,
        Parameters(PartRef { site: slug, name }): Parameters<PartRef>,
    ) -> Result<Json<PartDetail>, ToolError> {
        let site = site(&user, &slug, SitePolicy::view).await?;
        let part = part(&site, &name).await?;
        let live = PartUse::live(site.id).await?;
        let drafts = PartUse::drafts(site.id).await?;

        Ok(Json(PartDetail {
            summary: PartSummary::new(&part, PartUse::paths(&live, &name)),
            in_drafts_of: PartUse::paths(&drafts, &name),
            live_html: part.replaced_html().map(str::to_owned),
            releases: PartReleaseSummary::all_for(&part).await?,
            html: part.draft_html,
        }))
    }

    #[tool(
        description = "Make a shared part, or replace the draft of one, for HTML that several pages repeat, \
                       such as a header or footer. Nothing live changes until publish_part, or until a page \
                       that uses a new part is published. The HTML is checked first, as create_page checks a \
                       page. Read the shared-parts guide first. To change a part, send back what get_part gave \
                       with only that change.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
    )]
    async fn save_part(
        &self,
        Extension(user): Extension<User>,
        Parameters(NewPart { site: slug, name, html }): Parameters<NewPart>,
    ) -> Result<Json<SavedPart>, ToolError> {
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;

        let (mut part, warnings) = Part::save_draft(&site, &name, &html, &PipelineWorker::configured()).await??;
        part.load(Part::live_version).await?;

        Ok(Json(SavedPart {
            summary: PartSummary::new(&part, PartUse::paths(&PartUse::live(site.id).await?, &name)),
            warnings: lines(&warnings),
        }))
    }

    #[tool(
        description = "Publish a shared part's draft on every live page that uses it, all together. Every page is \
                       checked first, and an error on any of them changes nothing. The pages' own unpublished \
                       edits stay unpublished, but they get the site's current theme. Preview a page that uses \
                       the part first, and publish only when the user has asked for it or agreed to it.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn publish_part(
        &self,
        Extension(user): Extension<User>,
        Parameters(PartRef { site: slug, name }): Parameters<PartRef>,
    ) -> Result<Json<LivePart>, ToolError> {
        let part = part(&site(&user, &slug, SitePolicy::publish).await?.model, &name).await?;

        let published = publishing::publish_part(&part, &user, &PipelineWorker::configured()).await??;

        Ok(Json(LivePart::new(published)))
    }

    #[tool(
        description = "Put an earlier version of a shared part live again on every live page that uses it, as \
                       publish_part does. The draft is left as it is.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn rollback_part(
        &self,
        Extension(user): Extension<User>,
        Parameters(PartRollback {
            site: slug,
            name,
            version,
        }): Parameters<PartRollback>,
    ) -> Result<Json<LivePart>, ToolError> {
        let part = part(&site(&user, &slug, SitePolicy::publish).await?.model, &name).await?;

        let published =
            publishing::rollback_part(&part, version.as_deref(), &user, &PipelineWorker::configured()).await??;

        Ok(Json(LivePart::new(published)))
    }

    #[tool(
        description = "Delete a shared part and its history for good. Refused while any page's draft or live \
                       version uses it.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = false)
    )]
    async fn delete_part(
        &self,
        Extension(user): Extension<User>,
        Parameters(PartRef { site: slug, name }): Parameters<PartRef>,
    ) -> Result<Json<Removed>, ToolError> {
        let part = part(&site(&user, &slug, SitePolicy::edit_pages).await?.model, &name).await?;

        publishing::delete_part(&part).await?.map_err(|paths| {
            ToolError::invalid(format!(
                "The part is still used on {}. Take it off those pages, and publish the ones that are live, first.",
                paths.join(", ")
            ))
        })?;

        Ok(Json(Removed { removed: true }))
    }

    #[tool(
        description = "List a site's images, newest first. Use an image's url as an <img> src on any of the \
                       site's pages (or in a srcset, or a CSS url()), with its width and height and real alt \
                       text. A page can't be previewed or published with an /assets/ image that isn't here.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn list_media(
        &self,
        Extension(user): Extension<User>,
        Parameters(SiteRef { site: slug }): Parameters<SiteRef>,
    ) -> Result<Json<MediaList>, ToolError> {
        Ok(Json(MediaList {
            media: Media::all_for(&site(&user, &slug, SitePolicy::view).await?.model).await?,
        }))
    }

    #[tool(
        description = "Get a signed link to upload one image file to a site, for assistants that can run a \
                       shell command: run the curl command it gives, with FILE replaced by the image's path, \
                       then call finish_upload. WebP, AVIF, PNG, JPEG or GIF, not SVG, up to 10 MB. The link \
                       works for 15 minutes. If you can't run commands, ask the user to upload the image on the \
                       site's page in the Loft.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = false)
    )]
    async fn request_upload(
        &self,
        Extension(user): Extension<User>,
        Parameters(UploadRequest { site: slug, name }): Parameters<UploadRequest>,
    ) -> Result<Json<SignedUpload>, ToolError> {
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;

        let (upload, request) = media::request_upload(&site, &user, &name).await?;
        let headers: Vec<(String, String)> = request
            .headers
            .iter()
            .map(|(name, value)| (name.to_string(), value.to_str().unwrap_or_default().to_owned()))
            .collect();
        let header_flags: String = headers
            .iter()
            .map(|(name, value)| format!(" -H {}", shell_quote(&format!("{name}: {value}"))))
            .collect();
        let curl = format!(
            "curl --fail -X {} --upload-file FILE{header_flags} {}",
            request.method,
            shell_quote(&request.url)
        );

        Ok(Json(SignedUpload {
            upload: upload.id,
            method: request.method.to_string(),
            url: request.url,
            headers,
            curl,
            expires_at: upload.expires_at.to_string(),
        }))
    }

    #[tool(
        description = "Add the image sent to a request_upload link to the site's media library. Returns it as \
                       list_media does. The same image added twice is the same entry.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = true)
    )]
    async fn finish_upload(
        &self,
        Extension(user): Extension<User>,
        Parameters(UploadRef { site: slug, upload }): Parameters<UploadRef>,
    ) -> Result<Json<MediaSummary>, ToolError> {
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;

        let media = media::finish_upload(&site, &user, upload).await??;

        Ok(Json(MediaSummary::from(&media)))
    }

    #[tool(
        description = "Fetch an image from a public https URL into a site's media library. Returns it as \
                       list_media does. WebP, AVIF, PNG, JPEG or GIF, not SVG, up to 10 MB. Only import images \
                       the user owns or may use.",
        annotations(read_only_hint = false, destructive_hint = false, open_world_hint = true)
    )]
    async fn import_image(
        &self,
        Extension(user): Extension<User>,
        Parameters(ImageImport { site: slug, url, name }): Parameters<ImageImport>,
    ) -> Result<Json<MediaSummary>, ToolError> {
        let site = site(&user, &slug, SitePolicy::edit_pages).await?;

        let media = media::import(&site, &user, &url, name.as_deref()).await??;

        Ok(Json(MediaSummary::from(&media)))
    }

    #[tool(
        description = "Delete an image from a site's media library. Owners only. An image a page's draft, live \
                       version or any earlier version uses, or a shared part or the theme uses, can't be deleted, so no page can \
                       lose it.",
        annotations(read_only_hint = false, destructive_hint = true, open_world_hint = true)
    )]
    async fn delete_media(
        &self,
        Extension(user): Extension<User>,
        Parameters(MediaRef { site: slug, url }): Parameters<MediaRef>,
    ) -> Result<Json<Removed>, ToolError> {
        let site = site_for(
            &user,
            &slug,
            SitePolicy::delete_media,
            "Only the site's owners can delete images.",
        )
        .await?;

        media::delete(&site, &url).await??;

        Ok(Json(Removed { removed: true }))
    }

    #[tool(
        description = "Check a whole HTML document against the site's house rules and theme without saving it. \
                       Errors would refuse a save; warnings wouldn't.",
        annotations(read_only_hint = true, destructive_hint = false, open_world_hint = false)
    )]
    async fn check_page(
        &self,
        Extension(user): Extension<User>,
        Parameters(PageDraft { site: slug, html }): Parameters<PageDraft>,
    ) -> Result<Json<CheckedPage>, ToolError> {
        let site = site(&user, &slug, SitePolicy::view).await?;

        let parts = Part::drafts(site.id).await?;
        let problems = match check_draft(&html, &parts, &site.draft_css, &PipelineWorker::configured()).await? {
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
        ServerConfig::new(
            ServerCapabilities::builder()
                .enable_tools()
                .enable_resources()
                .enable_skills()
                .build(),
        )
        .with_server_info(Implementation::new("loft", env!("CARGO_PKG_VERSION")))
        .with_instructions(INSTRUCTIONS.to_string())
    }

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        Ok(guides::list_skills())
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        guides::get_skill(&request.uri)
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(guides::list_resources())
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        guides::read_resource(&request.uri).map(Into::into)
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
        caller
            .context
            .scope(self.tool_router.call(call))
            .await
            .map_err(|error| with_request_id(error, caller.request_id.as_deref()))
    }
}

/// Ends an internal error's message with the request's ID, which its log lines carry.
fn with_request_id(mut error: ErrorData, request_id: Option<&str>) -> ErrorData {
    if let (ErrorCode::INTERNAL_ERROR, Some(id)) = (error.code, request_id) {
        error.message = format!("{} Error id: {id}.", error.message).into();
    }
    error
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
