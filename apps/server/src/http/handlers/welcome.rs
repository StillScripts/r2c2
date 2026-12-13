use laravel::view::{View, view};

/// How long Cloudflare and browsers keep the home page: browsers for five minutes, Cloudflare until
/// the deploy workflow purges it, and a stale copy for a week while the server is down (ADR-041).
const CACHE_CONTROL: &str = "public, max-age=300, s-maxage=31536000, stale-if-error=604800";

/// Lofty's public home page. It reads no session, so every visitor gets the same cacheable page.
pub async fn show() -> View {
    view("home", ()).with_header("cache-control", CACHE_CONTROL)
}
