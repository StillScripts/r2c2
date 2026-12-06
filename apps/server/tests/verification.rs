use app::mail::TEST_INBOX;
use app::models::User;
use laravel::auth::VerificationEmail;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn an_unverified_user_is_kept_out_of_the_loft(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory().unverified() { email: "alex@example.com" }).await?;

    app.get("/").acting_as(&user).await.assert_redirect_to("/verify-email");
    app.post("/access-tokens")
        .acting_as(&user)
        .form([("name", "laptop")])
        .await
        .assert_redirect_to("/verify-email");

    app.get("/verify-email")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("auth/VerifyEmail")
        .equals("email", "alex@example.com");

    app.post("/sign-out").acting_as(&user).await.assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_verified_user_skips_the_notice(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = User::factory().create().await?;

    app.get("/verify-email").acting_as(&user).await.assert_redirect_to("/");
    app.post("/verify-email").acting_as(&user).await.assert_redirect_to("/");
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn a_user_can_verify_with_a_new_link(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified() { email: "alex@example.com" }).await?;

    app.post("/verify-email")
        .acting_as(&user)
        .follow_redirects()
        .await
        .assert_inertia()
        .component("auth/VerifyEmail")
        .flash("status", "We've sent you a new link.");

    let emails = mail.queued::<VerificationEmail>();
    assert!(emails[0].has_to("alex@example.com"));
    let link = &emails[0].mailable().url;

    app.get(link).acting_as(&user).await.assert_redirect_to("/");

    let user = User::find(user.id).await?.expect("a user");
    assert!(user.email_verified_at.is_some());
    app.get("/").acting_as(&user).await.assert_inertia().component("Home");

    Ok(())
}

#[laravel::test]
async fn a_link_only_verifies_the_user_it_was_sent_to(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let alex = User::factory().unverified().create().await?;
    let sam = User::factory().unverified().create().await?;

    app.post("/verify-email").acting_as(&alex).await;
    let link = mail.queued::<VerificationEmail>()[0].mailable().url.clone();

    app.get(&link).acting_as(&sam).await.assert_redirect_to("/verify-email");
    app.get(format!("{link}x"))
        .acting_as(&alex)
        .await
        .assert_redirect_to("/verify-email");

    assert!(!is_verified(&sam).await?);
    assert!(!is_verified(&alex).await?);

    Ok(())
}

async fn is_verified(user: &User) -> laravel::Result<bool> {
    let user = User::find(user.id).await?.expect("a user");
    Ok(user.email_verified_at.is_some())
}

fn test_mode_app() -> Application {
    app::testing::configure()
        .with_envs([("RESEND_TEST_MODE", "true")])
        .create()
}

#[laravel::test(app = test_mode_app)]
async fn sends_links_to_the_test_inbox_in_test_mode(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified() { email: "alex@example.com" }).await?;

    app.post("/verify-email").acting_as(&user).await;

    mail.assert_queued_where::<VerificationEmail>(|queued| {
        queued.has_to(TEST_INBOX) && !queued.has_to("alex@example.com")
    });

    Ok(())
}
