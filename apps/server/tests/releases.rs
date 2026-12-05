use app::models::{Page, PageVersion, Release, Site, Stylesheet, Theme, User};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn version() -> laravel::Result<PageVersion> {
    let site = Site::factory().create().await?;
    let page = create!(Page::factory() { site: &site }).await?;
    let theme = create!(Theme::factory() { site: &site }).await?;
    let stylesheet = Stylesheet::factory().for_theme(&theme).create().await?;

    PageVersion::factory().for_page(&page, &stylesheet).create().await
}

#[laravel::test]
async fn a_page_loads_its_releases_and_their_versions(_app: Application) -> laravel::Result<()> {
    let version = version().await?;
    Release::factory().of(&version).create().await?;
    create!(Release::factory() { page_id: version.page_id }).await?;

    let mut page = Page::find_or_fail(version.page_id).await?;
    page.load(Page::releases.with(Release::page_version)).await?;

    assert_eq!(page.releases.len(), 2);
    assert_eq!(page.releases[0].page_version.as_ref().map(|v| v.id), Some(version.id));
    assert!(page.releases[1].page_version.is_none());

    Ok(())
}

#[laravel::test]
async fn a_site_reaches_its_releases_through_its_pages(_app: Application) -> laravel::Result<()> {
    let version = version().await?;
    Release::factory().of(&version).create().await?;
    Release::factory().create().await?;

    let page = Page::find_or_fail(version.page_id).await?;
    let mut site = Site::find_or_fail(page.site_id).await?;
    site.load(Site::releases).await?;

    assert_eq!(site.releases.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_released_version_cannot_be_deleted(_app: Application) -> laravel::Result<()> {
    let version = version().await?;
    Release::factory().of(&version).create().await?;

    let id = version.id;
    assert!(version.delete().await.is_err());
    assert!(PageVersion::find(id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn deleting_the_releaser_keeps_the_release(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let release = create!(Release::factory() { user_id: user.id }).await?;

    user.delete().await?;

    assert_eq!(Release::find_or_fail(release.id).await?.user_id, None);

    Ok(())
}

#[laravel::test]
async fn deleting_a_page_removes_its_history(_app: Application) -> laravel::Result<()> {
    let version = version().await?;
    Release::factory().of(&version).create().await?;

    Page::find_or_fail(version.page_id).await?.delete().await?;

    assert_eq!(Release::query().count().await?, 0);
    assert_eq!(PageVersion::query().count().await?, 0);

    Ok(())
}
