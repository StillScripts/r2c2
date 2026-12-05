use app::models::{Site, Stylesheet, Theme};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_stylesheet_is_compiled_from_its_sites_theme(_app: Application) -> laravel::Result<()> {
    let theme = Theme::factory().create().await?;

    let mut stylesheet = Stylesheet::factory().for_theme(&theme).create().await?;
    stylesheet.load((Stylesheet::site, Stylesheet::theme)).await?;

    assert_eq!(stylesheet.theme.id, theme.id);
    assert_eq!(stylesheet.site.id, theme.site_id);
    assert_eq!(Site::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_site_stores_each_stylesheet_once(_app: Application) -> laravel::Result<()> {
    let theme = Theme::factory().create().await?;
    create!(Stylesheet::factory().for_theme(&theme) { hash: "abc123" }).await?;

    let error = create!(Stylesheet::factory().for_theme(&theme) { hash: "abc123" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn a_theme_in_use_cannot_be_deleted(_app: Application) -> laravel::Result<()> {
    let theme = Theme::factory().create().await?;
    Stylesheet::factory().for_theme(&theme).create().await?;

    let id = theme.id;
    assert!(theme.delete().await.is_err());
    assert!(Theme::find(id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_stylesheets(_app: Application) -> laravel::Result<()> {
    let theme = Theme::factory().create().await?;
    Stylesheet::factory().for_theme(&theme).create().await?;

    Site::find_or_fail(theme.site_id).await?.delete().await?;

    assert_eq!(Stylesheet::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn compiling_the_same_css_reuses_its_stylesheet(_app: Application) -> laravel::Result<()> {
    let theme = Theme::factory().create().await?;
    let later = Theme::snapshot(theme.site_id, "@theme { --color-ink: #222; }").await?;

    let stylesheet = Stylesheet::snapshot(&theme, ".p-4{padding:1rem}").await?;
    let again = Stylesheet::snapshot(&later, ".p-4{padding:1rem}").await?;
    let other = Stylesheet::snapshot(&theme, ".p-2{padding:.5rem}").await?;

    assert_eq!(again.id, stylesheet.id);
    assert_eq!(again.theme_id, theme.id);
    assert_eq!(stylesheet.site_id, theme.site_id);
    assert_eq!(stylesheet.hash, app::html::hash_content(".p-4{padding:1rem}"));
    assert_ne!(other.id, stylesheet.id);

    Ok(())
}
