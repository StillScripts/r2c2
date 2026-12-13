use app::mail::VerifyYourEmail;
use app::models::User;
use laravel::mail;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_are_sent_to_sign_in(app: Application) {
    app.get("/home").await.assert_redirect_to("/sign-in");

    app.get("/sign-in").await.assert_inertia().component("auth/SignIn");
    app.get("/sign-up").await.assert_inertia().component("auth/SignUp");
}

#[laravel::test]
async fn a_visitor_can_create_an_account(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let response = app
        .post("/sign-up")
        .form([
            ("name", " Alex Morgan "),
            ("email", "Alex@Example.com"),
            ("password", "correct horse"),
        ])
        .await;

    let user = User::first_where(User::email.eq("alex@example.com"))
        .await?
        .expect("a user");
    assert_eq!(user.name, "Alex Morgan");
    assert!(user.email_verified_at.is_none());
    response
        .assert_redirect_to("/verify-email")
        .assert_authenticated_as(&user);
    mail.assert_queued_where::<VerifyYourEmail>(|queued| queued.has_to("alex@example.com"));

    app.get("/verify-email")
        .with_cookies_from(&response)
        .await
        .assert_inertia()
        .component("auth/VerifyEmail")
        .equals("email", "alex@example.com")
        .equals("user.name", "Alex Morgan")
        .missing("user.password");

    Ok(())
}

#[laravel::test]
async fn an_account_needs_a_new_email_and_a_long_enough_password(app: Application) -> laravel::Result<()> {
    create!(User::factory() { email: "taken@example.com" }).await?;

    app.post("/sign-up")
        .form([("name", "Alex"), ("email", "Taken@example.com"), ("password", "short")])
        .await
        .assert_invalid(&["email", "password"])
        .assert_valid(&["name"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_user_can_sign_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory() { email: "alex@example.com", password: "password" }).await?;

    app.post("/sign-in")
        .form([("email", "ALEX@example.com"), ("password", "password")])
        .await
        .assert_redirect_to("/home")
        .assert_authenticated_as(&user);
    mail.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn an_unverified_user_gets_a_fresh_link_when_they_sign_in(app: Application) -> laravel::Result<()> {
    let mail = mail::fake();
    let user = create!(User::factory().unverified() {
        name: "Alex Morgan",
        email: "alex@example.com",
        password: "password",
    })
    .await?;

    app.post("/sign-in")
        .form([("email", "alex@example.com"), ("password", "password")])
        .await
        .assert_redirect_to("/verify-email")
        .assert_authenticated_as(&user);

    let emails = mail.queued::<VerifyYourEmail>();
    assert_eq!(emails.len(), 1);
    assert!(emails[0].has_to("alex@example.com"));
    assert_eq!(emails[0].mailable().name, "Alex");

    let email = mail::render(emails[0].mailable().clone())?;
    let html = email.html().expect("an HTML body");
    assert!(html.contains("Welcome home, Alex."));
    assert!(html.contains(&emails[0].mailable().url.replace('&', "&amp;")));
    assert!(email.text().expect("a text body").contains("Welcome home, Alex."));

    Ok(())
}

#[laravel::test]
async fn a_wrong_password_signs_nobody_in(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/sign-in")
        .form([("email", user.email.as_str()), ("password", "wrong")])
        .await
        .assert_invalid(&["email"])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn repeated_failures_are_slowed_down(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    for _ in 0..5 {
        app.post("/sign-in")
            .form([("email", user.email.as_str()), ("password", "wrong")])
            .await
            .assert_invalid_messages(&[("email", "do not match")]);
    }

    app.post("/sign-in")
        .form([("email", user.email.as_str()), ("password", "password")])
        .await
        .assert_invalid_messages(&[("email", "Too many tries")])
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn a_user_can_sign_out(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/sign-out")
        .acting_as(&user)
        .await
        .assert_redirect_to("/sign-in")
        .assert_guest();

    Ok(())
}

#[laravel::test]
async fn signed_in_users_skip_the_sign_in_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.get("/sign-in").acting_as(&user).await.assert_redirect_to("/home");
    app.get("/sign-up").acting_as(&user).await.assert_redirect_to("/home");

    Ok(())
}

#[laravel::test]
async fn the_first_account_is_an_admin(app: Application) -> laravel::Result<()> {
    let _mail = mail::fake();
    let first = app
        .post("/sign-up")
        .form([
            ("name", "Alex"),
            ("email", "alex@example.com"),
            ("password", "correct horse"),
        ])
        .await;
    app.post("/sign-up")
        .form([
            ("name", "Sam"),
            ("email", "sam@example.com"),
            ("password", "correct horse"),
        ])
        .await;

    let alex = User::by_email("alex@example.com").await?.expect("alex");
    let sam = User::by_email("sam@example.com").await?.expect("sam");
    assert!(alex.is_admin);
    assert!(!sam.is_admin);

    app.get("/verify-email")
        .with_cookies_from(&first)
        .await
        .assert_inertia()
        .equals("user.is_admin", true);

    Ok(())
}
