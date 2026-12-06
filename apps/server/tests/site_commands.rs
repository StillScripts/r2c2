use app::models::{Domain, Role, Site, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn site_create_makes_a_site_with_its_address_and_owner(app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() { email: "owner@example.com" }).await?;

    app.command_args(["site:create", "Harbour Bakery", "--owner", "Owner@Example.com"])
        .await
        .assert_successful()
        .assert_error_output_contains("owned by owner@example.com");

    let site = Site::first_where(Site::slug.eq("harbour-bakery"))
        .await?
        .expect("the site");
    assert_eq!(site.role_of(&owner).await?, Some(Role::Owner));
    assert!(
        Domain::first_where(Domain::hostname.eq(site.address_hostname()))
            .await?
            .is_some()
    );

    Ok(())
}

#[laravel::test]
async fn site_create_makes_the_owners_account_from_prompts(app: Application) -> laravel::Result<()> {
    app.command_args(["site:create", "Harbour Bakery", "--owner", "new@example.com"])
        .expects_question("Their name", "Ada")
        .expects_password("A password for them", "a-good-password")
        .await
        .assert_successful();

    let user = User::first_where(User::email.eq("new@example.com"))
        .await?
        .expect("the account");
    assert_eq!(user.name, "Ada");
    let site = Site::first_where(Site::slug.eq("harbour-bakery"))
        .await?
        .expect("the site");
    assert_eq!(site.role_of(&user).await?, Some(Role::Owner));

    Ok(())
}

#[laravel::test]
async fn site_add_member_adds_an_editor_and_makes_the_first_member_owner(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let first = User::factory().create().await?;
    let second = User::factory().create().await?;

    app.command_args(["site:add-member", &site.slug, &first.email])
        .await
        .assert_successful()
        .assert_error_output_contains("as owner");
    app.command_args(["site:add-member", &site.slug, &second.email])
        .await
        .assert_successful()
        .assert_error_output_contains("as editor");
    app.command_args(["site:add-member", &site.slug, &second.email])
        .await
        .assert_failed()
        .assert_error_output_contains("already a member");

    assert_eq!(site.role_of(&first).await?, Some(Role::Owner));
    assert_eq!(site.role_of(&second).await?, Some(Role::Editor));

    Ok(())
}

#[laravel::test]
async fn site_add_member_refuses_what_it_cant_do(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;

    app.command_args(["site:add-member", "no-such-site", &user.email])
        .await
        .assert_failed()
        .assert_error_output_contains("There's no site `no-such-site`.");
    app.command_args(["site:add-member", &site.slug, &user.email, "--role", "admin"])
        .await
        .assert_failed()
        .assert_error_output_contains("`admin` isn't a role: use `owner` or `editor`.");
    app.command_args(["site:add-member", &site.slug, "nobody@example.com", "-n"])
        .await
        .assert_failed()
        .assert_error_output_contains("There's no account for nobody@example.com");

    assert_eq!(User::query().count().await?, 1);

    Ok(())
}
