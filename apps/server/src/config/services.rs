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
