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
