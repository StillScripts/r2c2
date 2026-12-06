use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// `packages/html`'s entry for the parts of the pipeline that run in Node (ADR-027).
#[derive(Debug, Clone, Section)]
pub struct HtmlPipeline {
    /// The script `vpx` runs, relative to the app's base path.
    #[env("HTML_PIPELINE_CLI", default = "../../packages/html/src/pipeline-cli.ts")]
    pub cli: String,
}

/// Cloudflare Turnstile, which guards the forms on published pages.
#[derive(Debug, Clone, Section)]
pub struct Turnstile {
    /// The public site key published forms carry. A page with a form won't publish without one.
    #[env("TURNSTILE_SITE_KEY")]
    pub site_key: Option<String>,
}

/// Where the edge Worker reads sites from: an R2 bucket through its S3 API, and a KV namespace
/// through Cloudflare's API (ADR-038). The edge counts as configured only when all are set.
#[derive(Debug, Clone, Section)]
pub struct CloudflareEdge {
    /// The account's R2 S3 endpoint, such as `https://<account>.r2.cloudflarestorage.com`.
    #[env("R2_ENDPOINT")]
    pub r2_endpoint: Option<String>,
    #[env("R2_BUCKET")]
    pub r2_bucket: Option<String>,
    #[env("R2_ACCESS_KEY_ID")]
    pub r2_access_key_id: Option<String>,
    #[env("R2_SECRET_ACCESS_KEY")]
    pub r2_secret_access_key: Option<String>,
    #[env("CLOUDFLARE_ACCOUNT_ID")]
    pub account_id: Option<String>,
    /// A token that can write the KV namespace.
    #[env("CLOUDFLARE_API_TOKEN")]
    pub api_token: Option<String>,
    #[env("CLOUDFLARE_KV_NAMESPACE_ID")]
    pub kv_namespace_id: Option<String>,
}

/// Every site's own address is `<slug>.<domain>` (ADR-015).
#[derive(Debug, Clone, Section)]
pub struct Sites {
    #[env("SITES_DOMAIN", default = "localhost")]
    pub domain: String,
}
