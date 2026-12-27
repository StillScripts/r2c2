use app::mail::{ResetYourPassword, VerifyYourEmail};
use app::models::{AccessToken, AuthorizationCode, Connection, ConnectionToken, User};
use laravel::mail;
use laravel::testing::prelude::*;
use laravel::testing::{TestRequest, TestResponse};
use serde_json::{Value, json};
use url::{Url, form_urlencoded};

const CLAUDE: &str = "https://claude.ai/oauth/mcp-oauth-client-metadata";
const CLAUDE_REDIRECT: &str = "https://claude.ai/api/mcp/auth_callback";
const CLAUDE_CODE: &str = "https://claude.ai/oauth/claude-code-client-metadata";
const CHATGPT: &str = "https://chatgpt.com/oauth/client.json";

/// The example pair from RFC 7636, appendix B.
const VERIFIER: &str = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
const CHALLENGE: &str = "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM";

/// Trimming, `+` and `%20` would all change this.
const STATE: &str = " a+b&c=ü/ ";

fn over_https() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://lofty.page/")
        .create()
}

/// A valid request from Claude, with `changes`: a value to replace, or `None` to leave it out.
fn authorize_url(changes: &[(&str, Option<&str>)]) -> String {
    let mut params = vec![
        ("response_type", "code"),
        ("client_id", CLAUDE),
        ("redirect_uri", CLAUDE_REDIRECT),
        ("code_challenge", CHALLENGE),
        ("code_challenge_method", "S256"),
        ("scope", "loft offline_access something_new"),
        ("state", STATE),
    ];
    for (name, value) in changes {
        params.retain(|(key, _)| key != name);
        params.extend(value.map(|value| (*name, value)));
    }
    let query = form_urlencoded::Serializer::new(String::new())
        .extend_pairs(params)
        .finish();
    format!("/oauth/authorize?{query}")
}

fn location(response: &TestResponse) -> Url {
    response
        .header("location")
        .expect("a redirect")
        .parse()
        .expect("an absolute URL")
}

fn param(url: &Url, name: &str) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.into_owned())
}

async fn answer(app: &Application, user: &User, url: &str, allow: bool) -> Url {
    let response = app
        .post(url)
        .acting_as(user)
        .form([("allow", if allow { "true" } else { "false" })])
        .await;
    location(&response)
}

/// Presses Allow, returning the code.
async fn allow(app: &Application, user: &User) -> String {
    param(&answer(app, user, &authorize_url(&[]), true).await, "code").expect("a code")
}

fn token(app: &Application, params: &[(&str, &str)]) -> TestRequest {
    app.post("/oauth/token").form(params.to_vec())
}

fn redeem(app: &Application, code: &str) -> TestRequest {
    token(app, &redemption(code))
}

fn redemption(code: &str) -> [(&str, &str); 5] {
    [
        ("grant_type", "authorization_code"),
        ("client_id", CLAUDE),
        ("redirect_uri", CLAUDE_REDIRECT),
        ("code_verifier", VERIFIER),
        ("code", code),
    ]
}

fn renew(app: &Application, refresh: &str) -> TestRequest {
    token(
        app,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", CLAUDE),
            ("refresh_token", refresh),
        ],
    )
}

/// The access and refresh tokens in a successful answer.
fn pair(response: &TestResponse) -> (String, String) {
    response.assert_ok();
    let body = response.json();
    let read = |name: &str| body[name].as_str().expect("a token").to_owned();
    (read("access_token"), read("refresh_token"))
}

async fn connect(app: &Application, user: &User) -> (String, String) {
    let code = allow(app, user).await;
    pair(&redeem(app, &code).await)
}

fn mcp(app: &Application, token: &str) -> TestRequest {
    app.post("/api/mcp")
        .token(token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": "list_sites", "arguments": {} },
        }))
        .header("accept", "application/json, text/event-stream")
}

#[laravel::test(app = over_https)]
async fn an_assistant_can_find_out_how_to_connect(app: Application) {
    let get = async |path: &str| app.get(format!("https://lofty.page{path}")).await;

    let metadata = "https://lofty.page/.well-known/oauth-protected-resource/api/mcp";
    let challenge = format!(r#"Bearer resource_metadata="{metadata}", scope="loft""#);
    let refused = get("/api/mcp").await;
    refused
        .assert_unauthorized()
        .assert_header("www-authenticate", &challenge);
    app.get("https://lofty.page/api/mcp")
        .token("loft_nope")
        .await
        .assert_unauthorized()
        .assert_header("www-authenticate", &format!(r#"{challenge}, error="invalid_token""#));

    for path in [
        "/.well-known/oauth-protected-resource/api/mcp",
        "/.well-known/oauth-protected-resource",
    ] {
        get(path)
            .await
            .assert_ok()
            .assert_header_missing("set-cookie")
            .assert_json(json!({
                "resource": "https://lofty.page/api/mcp",
                "resource_name": "Lofty",
                "authorization_servers": ["https://lofty.page"],
                "scopes_supported": ["loft"],
                "bearer_methods_supported": ["header"],
            }));
    }

    app.get("https://lofty.page/.well-known/oauth-authorization-server")
        .header("origin", "https://example.com")
        .await
        .assert_ok()
        .assert_header("access-control-allow-origin", "*")
        .assert_json_path("issuer", "https://lofty.page")
        .assert_json_path("authorization_endpoint", "https://lofty.page/oauth/authorize")
        .assert_json_path("token_endpoint", "https://lofty.page/oauth/token")
        .assert_json_path("code_challenge_methods_supported", json!(["S256"]))
        .assert_json_path("token_endpoint_auth_methods_supported", json!(["none"]))
        .assert_json_path("client_id_metadata_document_supported", true)
        .assert_json_path("authorization_response_iss_parameter_supported", true);
}

#[laravel::test]
async fn someone_connects_claude_uses_it_and_disconnects_it(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let url = authorize_url(&[]);

    app.get(&url)
        .acting_as(&user)
        .await
        .assert_header("x-frame-options", "DENY")
        .assert_header("content-security-policy", "frame-ancestors 'none'")
        .assert_inertia()
        .component("auth/Authorize")
        .equals("assistant", "Claude")
        .equals("destination", "claude.ai")
        .equals("local", false)
        .equals("action", url.as_str());

    let back = answer(&app, &user, &url, true).await;
    assert!(back.as_str().starts_with(&format!("{CLAUDE_REDIRECT}?")));
    assert_eq!(param(&back, "state").as_deref(), Some(STATE));
    assert_eq!(param(&back, "iss"), Some(app::oauth::issuer()));
    assert_eq!(Connection::query().count().await?, 0, "nothing is connected yet");

    let response = redeem(&app, &param(&back, "code").expect("a code")).await;
    response
        .assert_header("cache-control", "no-store")
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("expires_in", 3600)
        .assert_json_path("scope", "loft");
    let (access, refresh) = pair(&response);
    assert!(access.starts_with("loft_at_") && refresh.starts_with("loft_rt_"));
    mcp(&app, &access).await.assert_ok();

    let connection = Connection::first_where(Connection::user_id.eq(user.id))
        .await?
        .expect("a connection");
    app.get("/home")
        .acting_as(&user)
        .await
        .assert_inertia()
        .has_count("connections", 1)
        .equals("connections.0.name", "Claude")
        .has("connections.0.last_used_at");

    app.delete(format!("/connections/{}", connection.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/home");
    mcp(&app, &access).await.assert_unauthorized();
    renew(&app, &refresh).await.assert_json_path("error", "invalid_grant");
    assert_eq!(ConnectionToken::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn someone_can_only_disconnect_their_own_assistants(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let theirs = Connection::factory().create().await?;

    app.delete(format!("/connections/{}", theirs.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    assert!(Connection::find(theirs.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn cancelling_tells_the_assistant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let back = answer(&app, &user, &authorize_url(&[]), false).await;
    assert_eq!(param(&back, "error").as_deref(), Some("access_denied"));
    assert_eq!(param(&back, "state").as_deref(), Some(STATE));
    assert_eq!(param(&back, "iss"), Some(app::oauth::issuer()));
    assert_eq!(param(&back, "code"), None);
    assert_eq!(AuthorizationCode::query().count().await?, 0);

    Ok(())
}

/// Inertia can't follow a redirect to another site, so its visits are told where to go instead.
#[laravel::test]
async fn an_answer_from_the_page_leaves_for_the_assistant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post(authorize_url(&[]))
        .acting_as(&user)
        .header("x-inertia", "true")
        .form([("allow", "true")])
        .await;
    response.assert_status(409);
    let back: Url = response
        .header("x-inertia-location")
        .expect("somewhere to go")
        .parse()
        .expect("a URL");
    assert_eq!(back.host_str(), Some("claude.ai"));
    assert_eq!(param(&back, "state").as_deref(), Some(STATE));

    Ok(())
}

#[laravel::test]
async fn an_unknown_assistant_or_address_is_never_redirected_to(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let refused = [
        [
            ("client_id", Some("https://evil.com/client.json")),
            ("redirect_uri", Some("https://evil.com/cb")),
        ],
        [("client_id", None), ("redirect_uri", Some(CLAUDE_REDIRECT))],
        [("client_id", Some(CLAUDE)), ("redirect_uri", None)],
        [("client_id", Some(CHATGPT)), ("redirect_uri", Some(CLAUDE_REDIRECT))],
        [
            ("client_id", Some(CLAUDE)),
            ("redirect_uri", Some("https://claude.ai:8443/api/mcp/auth_callback")),
        ],
        [
            ("client_id", Some(CLAUDE)),
            ("redirect_uri", Some("https://claude.ai/api/mcp/auth_callback/")),
        ],
        [
            ("client_id", Some(CLAUDE)),
            ("redirect_uri", Some("https://claude.ai/api/mcp/auth_callback?a=b")),
        ],
        [
            ("client_id", Some(CLAUDE)),
            ("redirect_uri", Some("http://localhost/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://localhost.evil.com/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://localhost@evil.com/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://localhost:1@evil.com/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://user@localhost/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("https://localhost/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://localhost:8080/callback/../x")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://localhost:8080/callback#x")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("javascript:alert(1)//callback")),
        ],
        // These parse to an allowed address, but would hide the page's warning or confuse a browser.
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("HTTP://localhost:8080/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some(" http://localhost:8080/callback")),
        ],
        [
            ("client_id", Some(CLAUDE_CODE)),
            ("redirect_uri", Some("http://\u{ff4c}ocalhost:8080/callback")),
        ],
    ];

    let twice = format!("{}&client_id={CLAUDE}", authorize_url(&[]));
    for url in refused.iter().map(|changes| authorize_url(changes)).chain([twice]) {
        let page = app.get(&url).acting_as(&user).await;
        page.assert_status(400).assert_header_missing("location");
        page.assert_inertia()
            .component("Error")
            .equals("error.message", "We don't know this assistant.");

        // The page can't be trusted, so pressing Allow checks everything again.
        app.post(&url)
            .acting_as(&user)
            .form([("allow", "true")])
            .await
            .assert_status(400)
            .assert_header_missing("location");
    }
    assert_eq!(AuthorizationCode::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn claude_code_may_listen_on_any_port_and_the_page_warns(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for redirect in ["http://localhost:51234/callback", "http://127.0.0.1:9/callback"] {
        let url = authorize_url(&[("client_id", Some(CLAUDE_CODE)), ("redirect_uri", Some(redirect))]);
        app.get(&url)
            .acting_as(&user)
            .await
            .assert_inertia()
            .equals("assistant", "Claude Code")
            .equals("local", true);

        let back = answer(&app, &user, &url, true).await;
        assert!(back.as_str().starts_with(&format!("{redirect}?code=")), "{back}");
    }

    Ok(())
}

#[laravel::test]
async fn a_bad_request_goes_back_with_the_reason(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let mcp_url = app::oauth::mcp_url();

    app.get(authorize_url(&[("resource", Some(&mcp_url))]))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("auth/Authorize");

    for (name, value, error) in [
        ("response_type", Some("token"), "unsupported_response_type"),
        ("response_type", None, "invalid_request"),
        ("code_challenge", None, "invalid_request"),
        ("code_challenge", Some("too-short"), "invalid_request"),
        ("code_challenge_method", None, "invalid_request"),
        ("code_challenge_method", Some("plain"), "invalid_request"),
        ("resource", Some("https://example.com/mcp"), "invalid_target"),
    ] {
        let response = app.get(authorize_url(&[(name, value)])).acting_as(&user).await;
        let back = location(&response);
        assert!(back.as_str().starts_with(CLAUDE_REDIRECT));
        assert_eq!(param(&back, "error").as_deref(), Some(error), "{name}: {value:?}");
        assert_eq!(param(&back, "state").as_deref(), Some(STATE));
        assert_eq!(param(&back, "iss"), Some(app::oauth::issuer()));
    }

    Ok(())
}

#[laravel::test]
async fn a_guest_comes_back_after_signing_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let url = authorize_url(&[]);

    let guest = app.get(&url).await;
    guest.assert_redirect_to("/sign-in");
    app.post("/sign-in")
        .with_cookies_from(&guest)
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_redirect_to(&url);

    Ok(())
}

#[laravel::test]
async fn someone_new_comes_back_after_verifying(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let url = authorize_url(&[]);

    let guest = app.get(&url).await;
    let signed_up = app
        .post("/sign-up")
        .with_cookies_from(&guest)
        .form([
            ("name", "Alex"),
            ("email", "alex@example.com"),
            ("password", "a-long-password"),
        ])
        .await;
    let user = User::by_email("alex@example.com").await?.expect("an account");
    app.get(&url).acting_as(&user).await.assert_redirect_to("/verify-email");

    let link = mail.queued::<VerifyYourEmail>()[0].mailable().url.clone();
    app.get(&link)
        .with_cookies_from(&signed_up)
        .await
        .assert_redirect_to(&url);

    Ok(())
}

#[laravel::test]
async fn a_password_reset_disconnects_assistants_and_comes_back(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;
    let (access, refresh) = connect(&app, &user).await;
    let code = allow(&app, &user).await;
    let other = User::factory().create().await?;
    let (others_access, _) = connect(&app, &other).await;
    let (_, personal) = AccessToken::issue(&user, "Claude Code").await?;

    let url = authorize_url(&[]);
    let guest = app.get(&url).await;
    app.post("/forgot-password").form([("email", &user.email)]).await;
    let link = mail.queued::<ResetYourPassword>()[0].mailable().url.clone();
    let (_, rest) = link.split_once("/reset-password/").expect("a reset link");
    let reset = rest.split('?').next().expect("a token");
    app.post("/reset-password")
        .with_cookies_from(&guest)
        .form([("token", reset), ("email", &user.email), ("password", "a-new-password")])
        .await
        .assert_redirect_to(&url);

    mcp(&app, &access).await.assert_unauthorized();
    renew(&app, &refresh).await.assert_json_path("error", "invalid_grant");
    redeem(&app, &code).await.assert_json_path("error", "invalid_grant");
    mcp(&app, &others_access).await.assert_ok();
    mcp(&app, &personal).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_code_used_twice_disconnects_the_assistant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = allow(&app, &user).await;
    let (access, _) = pair(&redeem(&app, &code).await);

    redeem(&app, &code)
        .await
        .assert_status(400)
        .assert_header("cache-control", "no-store")
        .assert_json_path("error", "invalid_grant");
    mcp(&app, &access).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn a_code_only_works_for_the_request_it_answered(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = allow(&app, &user).await;

    for (name, value, error) in [
        ("client_id", CHATGPT, "invalid_grant"),
        ("redirect_uri", "http://localhost/callback", "invalid_grant"),
        ("code_verifier", CHALLENGE, "invalid_grant"),
        ("code", "nope", "invalid_grant"),
        ("grant_type", "password", "unsupported_grant_type"),
        ("resource", "https://example.com/mcp", "invalid_target"),
    ] {
        let mut params = redemption(&code).to_vec();
        params.retain(|(key, _)| *key != name);
        params.push((name, value));
        token(&app, &params)
            .await
            .assert_status(400)
            .assert_json_path("error", error);
    }
    for missing in 0..5 {
        let mut params = redemption(&code).to_vec();
        params.remove(missing);
        token(&app, &params)
            .await
            .assert_status(400)
            .assert_json_path("error", "invalid_request");
    }

    // None of those spent it.
    redeem(&app, &code).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn a_code_lasts_a_minute(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = allow(&app, &user).await;

    app.travel(61.seconds());
    redeem(&app, &code).await.assert_json_path("error", "invalid_grant");

    Ok(())
}

#[laravel::test]
async fn an_assistant_renews_its_access(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (first, refresh) = connect(&app, &user).await;

    app.travel(50.minutes());
    let (second, next) = pair(&renew(&app, &refresh).await);
    mcp(&app, &first).await.assert_ok();
    mcp(&app, &second).await.assert_ok();

    app.travel(20.minutes());
    mcp(&app, &first).await.assert_unauthorized();
    mcp(&app, &second).await.assert_ok();

    // Each renewal starts the 60 days again.
    app.travel(59.days());
    let (_, last) = pair(&renew(&app, &next).await);
    app.travel(61.days());
    renew(&app, &last).await.assert_json_path("error", "invalid_grant");

    Ok(())
}

#[laravel::test]
async fn a_refresh_token_may_be_retried_once_straight_away(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, refresh) = connect(&app, &user).await;

    let (_, lost) = pair(&renew(&app, &refresh).await);
    app.travel(10.seconds());
    let (access, kept) = pair(&renew(&app, &refresh).await);
    let (access_after, _) = pair(&renew(&app, &kept).await);
    mcp(&app, &access).await.assert_ok();

    // The answer that got lost was replaced, so whoever uses it isn't the assistant.
    renew(&app, &lost).await.assert_json_path("error", "invalid_grant");
    mcp(&app, &access_after).await.assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn reusing_a_refresh_token_disconnects_the_assistant(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    // Late.
    let (_, refresh) = connect(&app, &user).await;
    let (access, _) = pair(&renew(&app, &refresh).await);
    app.travel(31.seconds());
    renew(&app, &refresh).await.assert_json_path("error", "invalid_grant");
    mcp(&app, &access).await.assert_unauthorized();

    // A second time within the 30 seconds.
    let (_, refresh) = connect(&app, &user).await;
    renew(&app, &refresh).await.assert_ok();
    let (access, _) = pair(&renew(&app, &refresh).await);
    renew(&app, &refresh).await.assert_json_path("error", "invalid_grant");
    mcp(&app, &access).await.assert_unauthorized();

    // Once its replacement has been used, so the first answer did arrive.
    let (_, refresh) = connect(&app, &user).await;
    let (_, next) = pair(&renew(&app, &refresh).await);
    let (access, _) = pair(&renew(&app, &next).await);
    renew(&app, &refresh).await.assert_json_path("error", "invalid_grant");
    mcp(&app, &access).await.assert_unauthorized();
    assert_eq!(Connection::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_token_only_does_its_own_job(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (access, refresh) = connect(&app, &user).await;

    mcp(&app, &refresh).await.assert_unauthorized();
    renew(&app, &access).await.assert_json_path("error", "invalid_grant");
    token(
        &app,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", CHATGPT),
            ("refresh_token", &refresh),
        ],
    )
    .await
    .assert_json_path("error", "invalid_grant");

    // Neither mistake spent it.
    renew(&app, &refresh).await.assert_ok();

    Ok(())
}

#[laravel::test]
async fn expired_codes_tokens_and_connections_are_swept(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    connect(&app, &user).await;

    app.travel(2.hours());
    Connection::sweep().await?;
    assert_eq!(AuthorizationCode::query().count().await?, 0);
    assert_eq!(ConnectionToken::query().count().await?, 1, "the refresh token");
    assert_eq!(Connection::query().count().await?, 1);

    app.travel(61.days());
    Connection::sweep().await?;
    assert_eq!(Connection::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn secrets_are_stored_as_hashes(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let code = allow(&app, &user).await;
    let (access, refresh) = pair(&redeem(&app, &code).await);

    let codes: Vec<String> = AuthorizationCode::query()
        .get()
        .await?
        .into_iter()
        .map(|code| code.code_hash)
        .collect();
    let tokens = ConnectionToken::query()
        .get()
        .await?
        .into_iter()
        .map(|token| token.token_hash);
    for stored in codes.into_iter().chain(tokens) {
        assert_eq!(stored.len(), 64);
        assert!(![&code, &access, &refresh].contains(&&stored));
    }
    assert_eq!(
        serde_json::to_value(ConnectionToken::query().first().await?)?["token_hash"],
        Value::Null
    );

    Ok(())
}
