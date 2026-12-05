use app::models::Site;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_site_takes_its_slug_from_its_name(_app: Application) -> laravel::Result<()> {
    let site = create!(Site {
        name: "Harbour Bakery",
        draft_css: "",
    })
    .await?;

    assert_eq!(site.slug, "harbour-bakery");
    assert_eq!(site.revision, 0);
    assert_eq!(site.synced_revision, 0);

    Ok(())
}

#[laravel::test]
async fn a_given_slug_is_kept(_app: Application) -> laravel::Result<()> {
    let site = create!(Site {
        name: "Harbour Bakery",
        slug: "bakery",
        draft_css: "",
    })
    .await?;

    assert_eq!(site.slug, "bakery");

    Ok(())
}

#[laravel::test]
async fn two_sites_cannot_share_a_slug(_app: Application) -> laravel::Result<()> {
    create!(Site::factory() { slug: "bakery" }).await?;

    let error = create!(Site::factory() { slug: "bakery" }).await.unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}
