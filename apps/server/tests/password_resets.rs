mod common;

use app::mail::{ResetYourPassword, TEST_INBOX};
use app::models::User;
use laravel::mail;
use laravel::model::create;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

const SENT: &str = "If that email has an account, a reset link is on its way.";

/// The reset token in an emailed link: `/reset-password/{token}?email=…`.
fn token_in(url: &str) -> &str {
    let (_, rest) = url.split_once("/reset-password/").expect("a reset link");
    rest.split('?').next().expect("a token")
}

async fn request_link(app: &Application, email: &str) -> TestResponse {
    app.post("/forgot-password")
        .form([("email", email)])
        .follow_redirects()
        .await
}

#[laravel::test]
async fn the_sign_in_page_leads_to_the_forgot_password_page(app: Application) {
    app.get("/forgot-password")
        .await
        .assert_inertia()
        .component("auth/ForgotPassword");
}

#[laravel::test]
async fn a_member_is_emailed_a_reset_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    create!(User::factory() { name: "Alex Morgan", email: "alex@example.com" }).await?;

    request_link(&app, "Alex@Example.com")
        .await
        .assert_inertia()
        .component("auth/ForgotPassword")
        .flash("status", SENT);

    let emails = mail.queued::<ResetYourPassword>();
    assert_eq!(emails.len(), 1);
    assert!(emails[0].has_to("alex@example.com"));
    assert_eq!(emails[0].mailable().name, "Alex");
    assert!(emails[0].mailable().url.contains("/reset-password/"));

    let email = mail::render(emails[0].mailable().clone())?;
    assert!(email.html().expect("an HTML body").contains("A new key, Alex."));
    assert!(email.text().expect("a text body").contains("Choose a new password"));

    Ok(())
}

#[laravel::test]
async fn an_unknown_email_gets_the_same_reply_and_no_email(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();

    request_link(&app, "nobody@example.com")
        .await
        .assert_inertia()
        .flash("status", SENT);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_member_can_choose_a_new_password_and_is_signed_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "alex@example.com", password: "old password" }).await?;

    request_link(&app, "alex@example.com").await;
    let url = mail.queued::<ResetYourPassword>()[0].mailable().url.clone();

    app.get(&url)
        .await
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("email", "alex@example.com")
        .equals("expired", false);

    app.post("/reset-password")
        .form([
            ("token", token_in(&url)),
            ("email", "alex@example.com"),
            ("password", "new password"),
        ])
        .await
        .assert_redirect_to("/")
        .assert_authenticated_as(&user);

    app.post("/sign-in")
        .form([("email", "alex@example.com"), ("password", "old password")])
        .await
        .assert_invalid(&["email"]);
    app.post("/sign-in")
        .form([("email", "alex@example.com"), ("password", "new password")])
        .await
        .assert_redirect_to("/");

    app.get(&url).await.assert_inertia().equals("expired", true);

    Ok(())
}

#[laravel::test]
async fn a_bad_link_shows_as_expired_and_changes_nothing(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() { email: "alex@example.com" }).await?;

    app.get("/reset-password/not-a-token?email=alex%40example.com")
        .await
        .assert_inertia()
        .component("auth/ResetPassword")
        .equals("expired", true);

    app.post("/reset-password")
        .form([
            ("token", "not-a-token"),
            ("email", "alex@example.com"),
            ("password", "new password"),
        ])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    let unchanged = User::find(user.id).await?.expect("a user");
    assert_eq!(unchanged.password, user.password);

    Ok(())
}

#[laravel::test]
async fn resetting_from_the_email_also_verifies_it(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified() { email: "alex@example.com" }).await?;

    request_link(&app, "alex@example.com").await;
    let url = mail.queued::<ResetYourPassword>()[0].mailable().url.clone();

    app.post("/reset-password")
        .form([
            ("token", token_in(&url)),
            ("email", "alex@example.com"),
            ("password", "new password"),
        ])
        .await
        .assert_redirect_to("/");

    let user = User::find(user.id).await?.expect("a user");
    assert!(user.email_verified_at.is_some());

    Ok(())
}

#[laravel::test(app = common::test_mode_app)]
async fn sends_reset_links_to_the_test_inbox_in_test_mode(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    create!(User::factory() { email: "alex@example.com" }).await?;

    request_link(&app, "alex@example.com").await;

    mail.assert_queued_where::<ResetYourPassword>(|queued| {
        queued.has_to(TEST_INBOX) && !queued.has_to("alex@example.com")
    });

    Ok(())
}
