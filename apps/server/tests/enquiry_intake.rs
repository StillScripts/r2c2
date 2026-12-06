use app::html::FormField;
use app::mail::{NewEnquiry, TEST_INBOX};
use app::models::{Enquiry, Form, Membership, Page, Role, Site, User};
use app::signing::Signed;
use laravel::db::Json;
use laravel::mail;
use laravel::model::{create, joined};
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

const SECRET: &str = "test-signing-secret";
const PATH: &str = "/api/enquiries";

/// A site with an owner and an editor, and a live `/contact` page declaring a `contact` form.
struct Setup {
    site: Site,
    page: Page,
    form: Form,
}

async fn setup() -> laravel::Result<Setup> {
    let site = Site::factory().create().await?;
    for (email, role) in [("owner@example.com", Role::Owner), ("editor@example.com", Role::Editor)] {
        let user = create!(User::factory() { email: email }).await?;
        site.users().attach((&user, joined!(Membership { role: role }))).await?;
    }
    let page = create!(Page::factory() {
        site: &site,
        path: "/contact",
        live_path: Some("/contact"),
    })
    .await?;
    let form = create!(Form::factory() {
        site: &site,
        name: "contact",
        fields: Json(vec![
            field("name", "text", true, Some(20)),
            field("email", "email", true, None),
            field("message", "textarea", false, None),
        ]),
    })
    .await?;
    form.pages().attach(&page).await?;

    Ok(Setup { site, page, form })
}

fn field(name: &str, kind: &str, required: bool, max_length: Option<u32>) -> FormField {
    FormField {
        name: name.into(),
        kind: kind.into(),
        required,
        max_length,
    }
}

fn enquiry(data: Value) -> Value {
    json!({
        "form": "contact",
        "data": data,
        "source": { "page": "/contact", "referrer": "https://news.example", "utm": { "utm_source": "news" } },
    })
}

fn ada() -> Value {
    json!({ "name": "Ada", "email": "ada@example.com", "message": "Hello" })
}

/// Posts `body` signed as the edge signs it, for `site`.
async fn post(app: &Application, site: &str, body: &str) -> TestResponse {
    let header = Signed {
        site,
        method: "POST",
        path: PATH,
        body: body.as_bytes(),
    }
    .sign(SECRET, laravel::now().timestamp().as_second());
    app.post(PATH)
        .header("content-type", "application/json")
        .header("x-r2c2-site", site)
        .header("x-r2c2-signature", header)
        .body(body.to_owned())
        .await
}

async fn send(app: &Application, site: &Site, body: Value) -> TestResponse {
    post(app, &site.id.to_string(), &body.to_string()).await
}

#[laravel::test]
async fn stores_a_signed_enquiry_and_emails_the_members(app: Application) -> laravel::Result<()> {
    let Setup { site, page, form } = setup().await?;
    let mail = mail::fake();

    send(&app, &site, enquiry(ada()))
        .await
        .assert_status(201)
        .assert_json(json!({ "ok": true }));

    let stored = Enquiry::query().first().await?.expect("an enquiry");
    assert_eq!(
        (stored.site_id, stored.form_id, stored.page_id),
        (site.id, form.id, Some(page.id))
    );
    assert_eq!(stored.data.get("message").map(String::as_str), Some("Hello"));
    assert_eq!(stored.referrer.as_deref(), Some("https://news.example"));
    assert_eq!(stored.utm.get("utm_source").map(String::as_str), Some("news"));

    mail.assert_queued_times::<NewEnquiry>(1);
    mail.assert_queued_where::<NewEnquiry>(|queued| {
        let email = queued.mailable();
        queued.has_to("owner@example.com")
            && queued.has_to("editor@example.com")
            && email.reply_to.as_deref() == Some("ada@example.com")
            && email.subject == format!("New enquiry on {}: contact", site.name)
            && email.text.contains("name: Ada\nemail: ada@example.com\nmessage: Hello")
            && email.text.contains("Page: /contact")
            && email.text.contains("Campaign: source: news")
            && email.text.contains(&format!("/sites/{}", site.slug))
    });

    Ok(())
}

#[laravel::test]
async fn takes_a_post_without_a_source(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let _mail = mail::fake();

    send(&app, &site, json!({ "form": "contact", "data": ada() }))
        .await
        .assert_status(201);

    let stored = Enquiry::query().first().await?.expect("an enquiry");
    assert_eq!((stored.page_id, stored.referrer.as_deref()), (None, None));
    assert!(stored.utm.is_empty());

    Ok(())
}

fn test_mode_app() -> Application {
    app::testing::configure()
        .with_envs([("RESEND_TEST_MODE", "true")])
        .create()
}

#[laravel::test(app = test_mode_app)]
async fn sends_to_the_test_inbox_in_test_mode(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let mail = mail::fake();

    send(&app, &site, enquiry(ada())).await.assert_status(201);

    mail.assert_queued_where::<NewEnquiry>(|queued| {
        queued.has_to(TEST_INBOX)
            && !queued.has_to("owner@example.com")
            && queued
                .mailable()
                .text
                .ends_with("(Test mode: for owner@example.com, editor@example.com)")
    });

    Ok(())
}

#[laravel::test]
async fn refuses_bad_signatures(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let body = enquiry(ada()).to_string();

    app.post(PATH)
        .header("x-r2c2-site", site.id.to_string())
        .body(body.clone())
        .await
        .assert_status(401);
    app.post(PATH)
        .header("x-r2c2-site", site.id.to_string())
        .header(
            "x-r2c2-signature",
            format!("t={},v1={}", laravel::now().timestamp().as_second(), "0".repeat(64)),
        )
        .body(body.clone())
        .await
        .assert_status(401);

    let stale = Signed {
        site: &site.id.to_string(),
        method: "POST",
        path: PATH,
        body: body.as_bytes(),
    }
    .sign(SECRET, laravel::now().timestamp().as_second() - 61);
    app.post(PATH)
        .header("x-r2c2-site", site.id.to_string())
        .header("x-r2c2-signature", stale)
        .body(body)
        .await
        .assert_status(401);

    assert_eq!(Enquiry::query().count().await?, 0);

    Ok(())
}

fn unsigned_app() -> Application {
    app::testing::configure()
        .with_envs([("R2C2_SIGNING_SECRET", "")])
        .create()
}

#[laravel::test(app = unsigned_app)]
async fn refuses_everything_without_a_secret(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;

    send(&app, &site, enquiry(ada())).await.assert_status(503);

    Ok(())
}

#[laravel::test]
async fn refuses_a_body_that_is_too_big_or_not_an_enquiry(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let site_id = site.id.to_string();

    send(&app, &site, enquiry(json!({ "message": "x".repeat(32 * 1024) })))
        .await
        .assert_status(413);
    post(&app, &site_id, "").await.assert_status(400);
    // The framework refuses a body that isn't JSON before intake sees it.
    post(&app, &site_id, "not json").await.assert_status(400);
    post(&app, &site_id, r#"{"form":"contact"}"#)
        .await
        .assert_status(400)
        .assert_json(json!({ "ok": false, "errors": { "body": ["Invalid enquiry."] } }));
    send(&app, &site, json!({ "form": "Contact Us", "data": {} }))
        .await
        .assert_status(400);

    Ok(())
}

#[laravel::test]
async fn answers_not_found_for_an_unknown_site(app: Application) -> laravel::Result<()> {
    setup().await?;

    post(&app, "999", &enquiry(ada()).to_string()).await.assert_status(404);
    post(&app, "not-a-site", &enquiry(ada()).to_string())
        .await
        .assert_status(404);

    Ok(())
}

#[laravel::test]
async fn refuses_unknown_and_retired_forms(app: Application) -> laravel::Result<()> {
    let Setup { site, page, form } = setup().await?;
    let unknown = json!({ "ok": false, "errors": { "form": ["Unknown form."] } });

    send(&app, &site, json!({ "form": "newsletter", "data": ada() }))
        .await
        .assert_status(400)
        .assert_json(unknown.clone());

    form.pages().detach(&page).await?;
    send(&app, &site, enquiry(ada()))
        .await
        .assert_status(400)
        .assert_json(unknown);

    Ok(())
}

#[laravel::test]
async fn checks_the_fields(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;

    send(
        &app,
        &site,
        enquiry(json!({ "name": "A name far longer than twenty", "email": "nope" })),
    )
    .await
    .assert_status(400)
    .assert_json(json!({
        "ok": false,
        "errors": { "name": ["Too long (max 20)."], "email": ["Enter a valid email."] },
    }));
    send(&app, &site, enquiry(json!({ "name": "  ", "message": "Hi" })))
        .await
        .assert_status(400)
        .assert_json(json!({ "errors": { "name": ["Required."], "email": ["Required."] } }));

    assert_eq!(Enquiry::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn drops_fields_the_form_does_not_declare(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let _mail = mail::fake();

    send(
        &app,
        &site,
        enquiry(json!({ "name": "Ada", "email": "ada@example.com", "extra": "x" })),
    )
    .await
    .assert_status(201);

    let stored = Enquiry::query().first().await?.expect("an enquiry");
    assert!(!stored.data.contains_key("extra"));

    Ok(())
}

#[laravel::test]
async fn drops_a_repeat_within_ten_minutes(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let mail = mail::fake();

    send(&app, &site, enquiry(ada())).await.assert_status(201);
    send(&app, &site, enquiry(ada())).await.assert_status(201);
    // The same fields in another order, and an undeclared one, are still the same enquiry.
    send(
        &app,
        &site,
        enquiry(json!({ "message": "Hello", "extra": "x", "email": "ada@example.com", "name": "Ada" })),
    )
    .await
    .assert_status(201);
    assert_eq!(Enquiry::query().count().await?, 1);
    mail.assert_queued_times::<NewEnquiry>(1);

    app.travel(11.minutes());
    send(&app, &site, enquiry(ada())).await.assert_status(201);
    assert_eq!(Enquiry::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn limits_each_site_to_bursts_of_forty(app: Application) -> laravel::Result<()> {
    let Setup { site, .. } = setup().await?;
    let _mail = mail::fake();
    let numbered = |n: usize| enquiry(json!({ "name": format!("Visitor {n}"), "email": "v@example.com" }));

    for n in 0..40 {
        send(&app, &site, numbered(n)).await.assert_status(201);
    }
    send(&app, &site, numbered(40)).await.assert_status(429);

    // Another site has its own bucket.
    let other = setup_other_site().await?;
    send(&app, &other, json!({ "form": "contact", "data": ada() }))
        .await
        .assert_status(201);

    // Twenty a minute: one more every three seconds.
    app.travel(3.seconds());
    send(&app, &site, numbered(41)).await.assert_status(201);
    send(&app, &site, numbered(42)).await.assert_status(429);

    Ok(())
}

/// A second site with a live page declaring its own `contact` form.
async fn setup_other_site() -> laravel::Result<Site> {
    let site = Site::factory().create().await?;
    let page = create!(Page::factory() { site: &site, path: "/", live_path: Some("/") }).await?;
    let form = create!(Form::factory() {
        site: &site,
        name: "contact",
        fields: Json(vec![field("name", "text", true, None), field("email", "email", true, None)]),
    })
    .await?;
    form.pages().attach(&page).await?;
    Ok(site)
}
