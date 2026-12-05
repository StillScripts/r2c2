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
