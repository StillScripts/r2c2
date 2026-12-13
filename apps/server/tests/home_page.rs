use app::models::User;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_see_the_public_home_page(app: Application) {
    app.get("/")
        .await
        .assert_ok()
        .assert_view_is("home")
        .assert_see("Websites written by the AI you already use")
        .assert_see_html(r#"href="/sign-up""#);
}

#[laravel::test]
async fn members_see_the_same_page(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {}).await?;

    app.get("/").acting_as(&user).await.assert_ok().assert_view_is("home");

    Ok(())
}

#[laravel::test]
async fn cloudflare_can_cache_the_home_page(app: Application) {
    let response = app.get("/").await;

    response
        .assert_header_contains("cache-control", "public")
        .assert_header_contains("cache-control", "s-maxage=31536000")
        .assert_header_missing("set-cookie")
        .assert_header_missing("x-robots-tag");
}

#[laravel::test]
async fn the_loft_and_its_front_door_stay_out_of_search(app: Application) -> laravel::Result<()> {
    let user = create!(User::factory() {}).await?;

    app.get("/sign-in").await.assert_header("x-robots-tag", "noindex");
    app.get("/home").await.assert_header("x-robots-tag", "noindex");
    app.get("/home")
        .acting_as(&user)
        .await
        .assert_header("x-robots-tag", "noindex");

    Ok(())
}
