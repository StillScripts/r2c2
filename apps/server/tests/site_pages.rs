use app::models::{Membership, Page, Part, Role, Site, User};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_member_sees_the_sites_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = create!(Site::factory() { name: "Harbour Bakery" }).await?;
    user.sites()
        .attach((&site, joined!(Membership { role: Role::Editor })))
        .await?;
    create!(Page::factory() { site: &site, title: "Our bread", path: "/bread" }).await?;
    create!(Page::factory() { site: &site, title: "Harbour Bakery", path: "/" }).await?;
    create!(Page::factory() { title: "Someone else's", path: "/" }).await?;
    create!(Part::factory() { site: &site, name: "header" }).await?;
    Part::factory().create().await?;

    app.get(format!("/sites/{}", site.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Site")
        .equals("site.name", "Harbour Bakery")
        .equals("site.role", "editor")
        .has_count("pages", 2)
        .equals("pages.0.path", "/")
        .equals("pages.0.title", "Harbour Bakery")
        .equals("pages.0.live", false)
        .has("pages.0.updated_at")
        .equals("pages.1.path", "/bread")
        .missing("pages.0.draft_html")
        .has_count("parts", 1)
        .equals("parts.0.name", "header")
        .equals("parts.0.live", false)
        .has_count("parts.0.live_on", 0)
        .missing("parts.0.draft_html");

    Ok(())
}

#[laravel::test]
async fn a_new_site_has_no_pages(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::create_for(&user, "Harbour Bakery", Some(&user)).await?;

    app.get(format!("/sites/{}", site.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("site.role", "owner")
        .has_count("pages", 0);

    Ok(())
}

#[laravel::test]
async fn a_non_member_gets_a_404(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    create!(Page::factory() { site: &site }).await?;

    for path in [format!("/sites/{}", site.slug), "/sites/no-such-site".into()] {
        app.get(&path).acting_as(&user).await.assert_not_found();
    }

    Ok(())
}

#[laravel::test]
async fn a_guest_is_sent_to_sign_in(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;

    app.get(format!("/sites/{}", site.slug))
        .await
        .assert_redirect_to("/sign-in");

    Ok(())
}
