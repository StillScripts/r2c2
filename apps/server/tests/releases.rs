mod common;

use app::models::{Page, PageVersion, Release, Site, User};
use common::Fixture;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_page_loads_its_releases_and_their_versions(_app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    let version = fixture.version().await?;
    let Fixture { mut page, .. } = fixture;
    Release::factory().of(&version).create().await?;
    create!(Release::factory() { page_id: page.id }).await?;

    page.load(Page::releases.with(Release::page_version)).await?;

    assert_eq!(page.releases.len(), 2);
    assert_eq!(page.releases[0].page_version.as_ref().map(|v| v.id), Some(version.id));
    assert!(page.releases[1].page_version.is_none());

    Ok(())
}

#[laravel::test]
async fn a_site_reaches_its_releases_through_its_pages(_app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    Release::factory().of(&fixture.version().await?).create().await?;
    Release::factory().create().await?;

    let Fixture { mut site, .. } = fixture;
    site.load(Site::releases).await?;

    assert_eq!(site.releases.len(), 1);

    Ok(())
}

#[laravel::test]
async fn a_released_version_cannot_be_deleted(_app: Application) -> laravel::Result<()> {
    let version = Fixture::new().await?.version().await?;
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
    let fixture = Fixture::new().await?;
    Release::factory().of(&fixture.version().await?).create().await?;

    fixture.page.delete().await?;

    assert_eq!(Release::query().count().await?, 0);
    assert_eq!(PageVersion::query().count().await?, 0);

    Ok(())
}
