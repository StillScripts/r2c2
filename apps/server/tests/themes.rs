use app::models::{Site, Theme};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_site_snapshots_each_stylesheet_once(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    create!(Theme::factory() { site: &site, hash: "abc123" }).await?;

    let error = create!(Theme::factory() { site: &site, hash: "abc123" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn two_sites_may_share_a_stylesheet(_app: Application) -> laravel::Result<()> {
    create!(Theme::factory() { hash: "abc123" }).await?;
    create!(Theme::factory() { hash: "abc123" }).await?;

    assert_eq!(Theme::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_themes(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    create!(Theme::factory() { site: &site }).await?;
    site.load(Site::themes).await?;
    assert_eq!(site.themes.len(), 1);

    site.delete().await?;

    assert_eq!(Theme::query().count().await?, 0);

    Ok(())
}
