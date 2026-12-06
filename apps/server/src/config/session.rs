use laravel::config::session::Session;
use laravel::config::{self, Env};

/// Over HTTPS the session cookie gets a `__Host-` name (ADR-041). Sites live at
/// `<slug>.lofty.page`, beside the app on `lofty.page`, and browsers only accept a `__Host-`
/// cookie that is host-only, `Secure` and on `/`, so no site can set or shadow it. The
/// attributes it needs are fixed here, because a `__Host-` cookie with any other is dropped.
#[config::section]
fn session(env: &Env) -> Session {
    let mut session = Session::from_env(env);
    let https = env
        .get::<String>("APP_URL")
        .is_some_and(|url| url.starts_with("https://"));
    if https {
        if !session.cookie.starts_with("__Host-") {
            session.cookie = format!("__Host-{}", session.cookie);
        }
        session.secure = Some(true);
        session.path = "/".to_owned();
        session.domain = None;
    }
    session
}
