use laravel::Application;
use laravel::foundation::ApplicationBuilder;

/// Create a fresh application for tests, reading `.env.testing` or `.env` with the overrides below.
pub fn create() -> Application {
    configure().create()
}

pub fn configure() -> ApplicationBuilder {
    crate::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "true"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            // No edge, so a developer's Cloudflare settings never reach tests: syncs skip.
            // `tests/sync_edge.rs` sets fake ones and fakes the HTTP client.
            ("CLOUDFLARE_ACCOUNT_ID", ""),
            ("CLOUDFLARE_API_TOKEN", ""),
            ("CLOUDFLARE_KV_NAMESPACE_ID", ""),
            ("CLOUDFLARE_ZONE_ID", ""),
            // A database of its own per test, built from the migrations. File copies are reused
            // between tests, and a copy can come back before the last test's connection has let
            // go of it, which fails the next test's boot with "database is locked".
            ("DATABASE_URL", "sqlite::memory:"),
            ("FEATURE_STORE", "memory"),
            // Nothing answers here, so a test that forgets to fake the pipeline fails.
            ("HTML_PIPELINE_SECRET", "test-secret"),
            ("HTML_PIPELINE_URL", "http://pipeline.test"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("R2C2_SIGNING_SECRET", "test-signing-secret"),
            ("R2_ACCESS_KEY_ID", ""),
            ("R2_BUCKET", ""),
            ("R2_ENDPOINT", ""),
            ("R2_SECRET_ACCESS_KEY", ""),
            // Off, so tests see who an enquiry email is really for; one test turns it on.
            ("RESEND_TEST_MODE", "false"),
            ("SEARCH_ENGINE", "database"),
            ("SESSION_DRIVER", "memory"),
            // No address for root domains: `tests/client_domains.rs` sets one where it needs it.
            ("ROOT_DOMAIN_IP", ""),
            ("SITES_DOMAIN", "localhost"),
            ("SMS_SENDER", "log"),
            // Cloudflare's always-passes test key, so pages with forms publish.
            ("TURNSTILE_SITE_KEY", "1x00000000000000000000AA"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .refresh_database()
}
