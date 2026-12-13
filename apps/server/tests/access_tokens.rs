use app::models::{AccessToken, Membership, Role, Site, User};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;

#[laravel::test]
async fn home_offers_the_mcp_endpoint_and_lists_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    create!(AccessToken::factory() { user: &user, name: "Claude Code" }).await?;
    create!(AccessToken::factory() { name: "Someone else's" }).await?;

    app.get("/home")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Home")
        .has("mcp_url")
        .has_count("access_tokens", 1)
        .equals("access_tokens.0.name", "Claude Code")
        .missing("access_tokens.0.token_hash");

    Ok(())
}

#[laravel::test]
async fn home_lists_the_users_sites(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = create!(Site::factory() { name: "Harbour Bakery" }).await?;
    create!(Site::factory() { name: "Someone else's" }).await?;
    user.sites()
        .attach((&site, joined!(Membership { role: Role::Owner })))
        .await?;

    app.get("/home")
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Home")
        .has_count("sites", 1)
        .equals("sites.0.name", "Harbour Bakery")
        .equals("sites.0.slug", site.slug.as_str())
        .equals("sites.0.role", "owner");

    Ok(())
}

#[laravel::test]
async fn a_user_can_make_a_token_and_sees_it_once(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let response = app
        .post("/access-tokens")
        .acting_as(&user)
        .form([("name", " Claude Code ")])
        .await;
    response.assert_redirect_to("/home");

    let access_token = AccessToken::first_where(AccessToken::user_id.eq(user.id))
        .await?
        .expect("a token");
    assert_eq!(access_token.name, "Claude Code");

    let page = app
        .get("/home")
        .acting_as(&user)
        .with_cookies_from(&response)
        .await
        .assert_inertia();
    let token = page.page().flash["issued_token"].as_str().expect("a token");
    assert!(token.starts_with("loft_"));
    assert_eq!(
        AccessToken::authenticate(token).await?.map(|user| user.id),
        Some(user.id)
    );

    Ok(())
}

#[laravel::test]
async fn a_token_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    app.post("/access-tokens")
        .acting_as(&user)
        .form([("name", "")])
        .await
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn a_user_can_revoke_only_their_own_tokens(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (mine, token) = AccessToken::issue(&user, "Claude Code").await?;
    let theirs = AccessToken::factory().create().await?;

    app.delete(format!("/access-tokens/{}", theirs.id))
        .acting_as(&user)
        .await
        .assert_not_found();
    app.delete(format!("/access-tokens/{}", mine.id))
        .acting_as(&user)
        .await
        .assert_redirect_to("/home");

    assert!(AccessToken::find(mine.id).await?.is_none());
    assert!(AccessToken::find(theirs.id).await?.is_some());
    assert!(AccessToken::authenticate(&token).await?.is_none());

    Ok(())
}
