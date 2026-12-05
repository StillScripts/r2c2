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

#[laravel::test]
async fn publishing_the_same_css_reuses_its_snapshot(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let other = Site::factory().create().await?;

    let theme = Theme::snapshot(site.id, "@theme { --color-ink: #111; }").await?;
    let again = Theme::snapshot(site.id, "@theme { --color-ink: #111; }").await?;
    let changed = Theme::snapshot(site.id, "@theme { --color-ink: #222; }").await?;
    let elsewhere = Theme::snapshot(other.id, "@theme { --color-ink: #111; }").await?;

    assert_eq!(again.id, theme.id);
    assert_eq!(theme.hash, app::html::hash_content("@theme { --color-ink: #111; }"));
    assert_ne!(changed.id, theme.id);
    assert_ne!(elsewhere.id, theme.id);
    assert_eq!(Theme::query().count().await?, 3);

    Ok(())
}
