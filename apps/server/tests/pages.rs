use app::models::{Page, Site};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_page_takes_its_slug_from_its_title(_app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { title: "About Us" }).await?;

    assert_eq!(page.slug, "about-us");
    assert_eq!(page.live_version_id, None);

    Ok(())
}

#[laravel::test]
async fn pages_on_a_site_have_their_own_slugs(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    create!(Page::factory() { site: &site, slug: "about" }).await?;

    let error = create!(Page::factory() { site: &site, slug: "about" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn pages_on_a_site_have_their_own_paths(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    create!(Page::factory() { site: &site, path: "/" }).await?;

    let error = create!(Page::factory() { site: &site, path: "/" }).await.unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn two_sites_may_reuse_a_slug_and_path(_app: Application) -> laravel::Result<()> {
    create!(Page::factory() { slug: "home", path: "/" }).await?;
    create!(Page::factory() { slug: "home", path: "/" }).await?;

    assert_eq!(Page::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_pages(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    create!(Page::factory() { site: &site }).await?;
    site.load(Site::pages).await?;
    assert_eq!(site.pages.len(), 1);

    site.delete().await?;

    assert_eq!(Page::query().count().await?, 0);

    Ok(())
}
