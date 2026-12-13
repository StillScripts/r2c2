use app::domains::check_pending;
use app::jobs::{ForgetHostname, SyncTurnstile};
use app::models::{AccessToken, AuditLog, Domain, Membership, Role, Site, User};
use laravel::http::Method;
use laravel::http::client::{self, HttpFake};
use laravel::model::{create, joined};
use laravel::queue;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const HOSTNAMES: &str = "https://api.cloudflare.com/client/v4/zones/zone/custom_hostnames";
const WIDGET: &str =
    "https://api.cloudflare.com/client/v4/accounts/account/challenges/widgets/1x00000000000000000000AA";

/// An app with a Cloudflare zone for client domains and an account for Turnstile, but no R2 or KV.
fn cloudflare_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("CLOUDFLARE_ACCOUNT_ID", "account"),
            ("CLOUDFLARE_API_TOKEN", "token"),
            ("CLOUDFLARE_ZONE_ID", "zone"),
        ])
        .create()
}

/// A custom hostname as Cloudflare describes it.
fn custom_hostname(status: &str, ssl: &str) -> Value {
    json!({
        "success": true,
        "errors": [],
        "result": {
            "id": "ch_1",
            "hostname": "www.harbour.example",
            "status": status,
            "ssl": { "status": ssl, "validation_errors": [] },
            "verification_errors": [],
        },
    })
}

/// A zone that takes every hostname and reports it as `status`, and a widget listing `lofty.page`.
fn cloudflare(status: Value) -> HttpFake {
    client::fake()
        .with(&format!("{HOSTNAMES}/*"), status)
        .with(HOSTNAMES, custom_hostname("pending", "initializing"))
        .with(
            WIDGET,
            json!({
                "success": true,
                "result": { "name": "Lofty forms", "mode": "managed", "domains": ["lofty.page"], "sitekey": "1x" },
            }),
        )
        .prevent_stray_requests()
}

async fn owner() -> laravel::Result<(User, Site, String)> {
    member(Role::Owner).await
}

async fn member(role: Role) -> laravel::Result<(User, Site, String)> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    site.ensure_address().await?;
    user.sites().attach((&site, joined!(Membership { role }))).await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    Ok((user, site, token))
}

fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> TestRequest {
    app.post("/api/mcp")
        .token(token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        }))
        .header("accept", "application/json, text/event-stream")
}

async fn answer(request: TestRequest) -> Value {
    let mut body = request
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .json();
    body["result"]["structuredContent"].take()
}

async fn refusal(request: TestRequest) -> String {
    let body = request
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .json();
    body["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

async fn domain(hostname: &str) -> laravel::Result<Domain> {
    Ok(Domain::first_where(Domain::hostname.eq(hostname))
        .await?
        .expect("the domain"))
}

#[laravel::test(app = cloudflare_app)]
async fn an_owner_moves_a_site_to_their_own_domain(app: Application) -> laravel::Result<()> {
    let http = cloudflare(custom_hostname("active", "active"));
    let (_, site, token) = owner().await?;
    let address = site.address_hostname();

    let added = answer(call(
        &app,
        &token,
        "add_domain",
        json!({ "site": site.slug, "hostname": "https://WWW.Harbour.example/" }),
    ))
    .await;
    assert_eq!(
        added["domain"],
        json!({
            "hostname": "www.harbour.example",
            "state": "pending",
            "address": false,
            "dns": { "type": "CNAME", "name": "www.harbour.example", "target": "domains.localhost" },
            "problem": null,
        })
    );
    assert!(
        added["next_steps"]
            .as_str()
            .unwrap()
            .contains("CNAME record named www.harbour.example pointing to domains.localhost")
    );
    http.assert_sent(|request| {
        request.url() == HOSTNAMES
            && request.method() == Method::POST
            && request.data() == json!({ "hostname": "www.harbour.example", "ssl": { "method": "http", "type": "dv" } })
            && request.has_header("authorization", "Bearer token")
    });
    let pending = domain("www.harbour.example").await?;
    assert_eq!(pending.cloudflare_id.as_deref(), Some("ch_1"));

    assert_eq!(
        refusal(call(
            &app,
            &token,
            "set_primary_domain",
            json!({ "site": site.slug, "hostname": "www.harbour.example" }),
        ))
        .await,
        "www.harbour.example isn't verified yet. It can become the primary domain once its DNS record works."
    );

    check_pending().await?;
    assert!(domain("www.harbour.example").await?.verified_at.is_some());
    http.assert_sent(|request| {
        request.url() == WIDGET
            && request.method() == Method::PUT
            && request.data()
                == json!({ "name": "Lofty forms", "mode": "managed", "domains": ["harbour.example", "lofty.page"] })
    });

    let moved = answer(call(
        &app,
        &token,
        "set_primary_domain",
        json!({ "site": site.slug, "hostname": "www.harbour.example" }),
    ))
    .await;
    assert_eq!(moved["url"], "https://www.harbour.example");
    let states: Vec<(&str, &str)> = moved["domains"]
        .as_array()
        .unwrap()
        .iter()
        .map(|domain| (domain["hostname"].as_str().unwrap(), domain["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        states,
        [(address.as_str(), "redirect"), ("www.harbour.example", "primary")]
    );

    let removed = answer(call(
        &app,
        &token,
        "remove_domain",
        json!({ "site": site.slug, "hostname": "www.harbour.example" }),
    ))
    .await;
    assert_eq!(removed["url"], format!("https://{address}"));
    assert_eq!(removed["domains"][0]["state"], "primary");
    http.assert_sent(|request| request.url() == format!("{HOSTNAMES}/ch_1") && request.method() == Method::DELETE);
    assert_eq!(Site::find_or_fail(site.id).await?.primary_domain_id, None);

    let actions: Vec<String> = AuditLog::query()
        .filter(AuditLog::site_id.eq(site.id))
        .get()
        .await?
        .into_iter()
        .map(|log| log.action)
        .collect();
    assert_eq!(actions, ["domain.added", "domain.primary", "domain.removed"]);

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn a_domain_is_refused_with_a_reason(app: Application) -> laravel::Result<()> {
    let _http = cloudflare(custom_hostname("pending", "initializing"));
    let (_, site, token) = owner().await?;
    create!(Domain::factory() { hostname: "taken.example" }).await?;
    let add = |hostname: &str| {
        call(
            &app,
            &token,
            "add_domain",
            json!({ "site": site.slug, "hostname": hostname }),
        )
    };

    assert_eq!(
        refusal(add("not a domain")).await,
        "That isn't a domain name. Give one like www.example.com, without https:// or a path."
    );
    assert_eq!(
        refusal(add("shop.localhost")).await,
        "Domains under localhost are Lofty's own. Give a domain you own, like www.example.com."
    );
    assert_eq!(
        refusal(add("taken.example")).await,
        "Another site already has that domain."
    );
    answer(add("shop.example")).await;
    assert_eq!(refusal(add("shop.example")).await, "The site already has that domain.");
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "remove_domain",
            json!({ "site": site.slug, "hostname": site.address_hostname() }),
        ))
        .await,
        "A site's own address can't be removed."
    );
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "remove_domain",
            json!({ "site": site.slug, "hostname": "nope.example" }),
        ))
        .await,
        "The site has no domain nope.example. list_domains lists them."
    );

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn a_domain_cloudflare_refuses_is_not_saved(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with(
            HOSTNAMES,
            client::response().status(400).json(json!({
                "success": false,
                "errors": [{ "code": 1411, "message": "Custom hostname is not allowed." }],
                "result": null,
            })),
        )
        .prevent_stray_requests();
    let (_, site, token) = owner().await?;

    assert_eq!(
        refusal(call(
            &app,
            &token,
            "add_domain",
            json!({ "site": site.slug, "hostname": "bad.example" }),
        ))
        .await,
        "Cloudflare wouldn't take the domain: Custom hostname is not allowed."
    );
    assert!(Domain::first_where(Domain::hostname.eq("bad.example")).await?.is_none());

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn an_editor_sees_the_domains_but_cannot_change_them(app: Application) -> laravel::Result<()> {
    let _http = cloudflare(custom_hostname("pending", "initializing"));
    let (_, site, token) = member(Role::Editor).await?;

    let listed = answer(call(&app, &token, "list_domains", json!({ "site": site.slug }))).await;
    assert_eq!(listed["domains"][0]["hostname"], site.address_hostname());
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "add_domain",
            json!({ "site": site.slug, "hostname": "www.harbour.example" }),
        ))
        .await,
        "Only the site's owners can add domains."
    );

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn a_pending_domain_keeps_cloudflares_reason(_app: Application) -> laravel::Result<()> {
    let _http = cloudflare(json!({
        "success": true,
        "result": {
            "id": "ch_1",
            "status": "pending",
            "ssl": { "status": "pending_validation", "validation_errors": [] },
            "verification_errors": ["custom hostname does not CNAME to this zone."],
        },
    }));
    let pending = create!(Domain::factory() { cloudflare_id: "ch_1", verified_at: None::<Timestamp> }).await?;

    check_pending().await?;

    let checked = Domain::find_or_fail(pending.id).await?;
    assert_eq!(checked.verified_at, None);
    assert_eq!(
        checked.status.as_deref(),
        Some("pending, certificate pending_validation")
    );
    assert_eq!(
        checked.problem.as_deref(),
        Some("custom hostname does not CNAME to this zone.")
    );
    assert!(checked.checked_at.is_some());

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn a_domain_pending_for_a_week_is_checked_hourly(_app: Application) -> laravel::Result<()> {
    let http = cloudflare(custom_hostname("pending", "pending_validation"));
    let week_ago = laravel::now().minus(8.days());
    create!(Domain::factory() {
        cloudflare_id: "ch_1",
        verified_at: None::<Timestamp>,
        created_at: week_ago,
        checked_at: laravel::now().minus(10.minutes()),
    })
    .await?;

    check_pending().await?;

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test(app = cloudflare_app)]
async fn removing_a_verified_domain_forgets_its_route_and_turnstile_slot(app: Application) -> laravel::Result<()> {
    let _http = cloudflare(custom_hostname("active", "active"));
    let queue = queue::fake();
    let (_, site, token) = owner().await?;
    create!(Domain::factory() { site: &site, hostname: "www.harbour.example", cloudflare_id: "ch_1" }).await?;

    answer(call(
        &app,
        &token,
        "remove_domain",
        json!({ "site": site.slug, "hostname": "www.harbour.example" }),
    ))
    .await;

    queue.assert_pushed_where::<ForgetHostname>(|job| job.site_id == site.id && job.hostname == "www.harbour.example");
    queue.assert_pushed_where::<SyncTurnstile>(|job| job.removed.as_deref() == Some("harbour.example"));

    Ok(())
}

#[laravel::test]
async fn the_command_verifies_a_domain_without_cloudflare(app: Application) -> laravel::Result<()> {
    let (_, site, token) = owner().await?;

    let added = answer(call(
        &app,
        &token,
        "add_domain",
        json!({ "site": site.slug, "hostname": "shop.r2c2.test" }),
    ))
    .await;
    assert!(added["next_steps"].as_str().unwrap().contains("laravel domain:verify"));

    app.command("domain:verify shop.r2c2.test").await.assert_successful();

    assert!(domain("shop.r2c2.test").await?.verified_at.is_some());

    Ok(())
}
