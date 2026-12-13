use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Sentry {
    #[env("SENTRY_DSN")]
    pub dsn: Option<String>,
}

/// The `apps/pipeline` Worker, which runs the parts of the pipeline that need Tailwind or
/// html-validate (ADR-039).
#[derive(Debug, Clone, Section)]
pub struct HtmlPipeline {
    /// Where it answers: `vp run --filter pipeline dev` serves it on port 8788.
    #[env("HTML_PIPELINE_URL", default = "http://localhost:8788")]
    pub url: String,
    /// The bearer token it expects: its `PIPELINE_SECRET`.
    #[env("HTML_PIPELINE_SECRET", default = "")]
    pub secret: String,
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
    /// The sites domain's zone, where client domains are Cloudflare for SaaS custom hostnames.
    /// Unset, a client domain is saved without Cloudflare and `domain:verify` verifies it.
    #[env("CLOUDFLARE_ZONE_ID")]
    pub zone_id: Option<String>,
}

/// Every site's own address is `<slug>.<domain>` (ADR-015).
#[derive(Debug, Clone, Section)]
pub struct Sites {
    #[env("SITES_DOMAIN", default = "localhost")]
    pub domain: String,
    /// The fixed IPv4 address root client domains point an A record at: the VM, where Caddy
    /// redirects them to their site's primary domain (ADR-045). Unset, a root domain is saved with
    /// no record to add and `domain:verify` verifies it.
    #[env("ROOT_DOMAIN_IP")]
    pub root_ip: Option<String>,
}

/// Enquiry intake (spec 8.5): posts the edge has bot-checked and signed.
#[derive(Debug, Clone, Section)]
pub struct Enquiries {
    /// The secret the edge signs with: its `R2C2_SIGNING_SECRET`. Intake refuses everything
    /// without one.
    #[env("R2C2_SIGNING_SECRET")]
    pub signing_secret: Option<String>,
}

#[derive(Debug, Clone, Section)]
pub struct Resend {
    /// On unless set to false, so development never emails real people: every enquiry and
    /// verification email goes to Resend's test inbox instead.
    #[env("RESEND_TEST_MODE", default = true)]
    pub test_mode: bool,
}
