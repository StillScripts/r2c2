use laravel::testing::prelude::*;

fn over_https() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://lofty.page")
        .with_env("APP_NAME", "Lofty")
        .with_env("SESSION_DOMAIN", "lofty.page")
        .create()
}

/// Sites at `<slug>.lofty.page` must not be able to set or shadow the app's session (ADR-041).
#[laravel::test(app = over_https)]
async fn over_https_the_session_cookie_is_host_only(app: Application) {
    let session = &app.config().session;
    assert_eq!(session.cookie, "__Host-lofty_session");
    assert_eq!(session.secure, Some(true));
    assert_eq!(session.path, "/");
    assert_eq!(session.domain, None);

    app.get("/sign-in").await.assert_cookie_present("__Host-lofty_session");
}

#[laravel::test]
async fn over_http_the_session_cookie_keeps_its_name(app: Application) {
    assert!(!app.config().session.cookie.starts_with("__Host-"));
}
