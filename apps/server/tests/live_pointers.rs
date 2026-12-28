mod common;

use app::models::{Domain, Page, PageVersion, Site};
use common::Fixture;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn removing_the_primary_domain_clears_the_pointer(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let domain = create!(Domain::factory() { site: &site }).await?;
    site.set_primary_domain(Some(&domain)).await?;

    domain.delete().await?;

    assert_eq!(Site::find_or_fail(site.id).await?.primary_domain_id, None);

    Ok(())
}

#[laravel::test]
async fn the_primary_domain_must_be_a_verified_domain_of_the_site(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let elsewhere = Domain::factory().create().await?;
    let unverified = create!(Domain::factory().unverified() { site: &site }).await?;

    assert!(site.set_primary_domain(Some(&elsewhere)).await.is_err());
    assert!(site.set_primary_domain(Some(&unverified)).await.is_err());
    assert_eq!(Site::find_or_fail(site.id).await?.primary_domain_id, None);

    Ok(())
}

#[laravel::test]
async fn removing_the_live_version_clears_the_pointer(_app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    let version = fixture.version().await?;
    let Fixture { mut page, .. } = fixture;
    page.set_live_version(Some(&version), "/").await?;

    version.delete().await?;

    assert_eq!(Page::find_or_fail(page.id).await?.live_version_id, None);

    Ok(())
}

#[laravel::test]
async fn the_live_version_must_belong_to_the_page(_app: Application) -> laravel::Result<()> {
    let Fixture { mut page, .. } = Fixture::new().await?;
    let other = PageVersion::factory().create().await?;

    assert!(page.set_live_version(Some(&other), "/").await.is_err());
    assert_eq!(Page::find_or_fail(page.id).await?.live_version_id, None);

    Ok(())
}

#[laravel::test]
async fn a_pointer_must_name_a_real_row(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let mut page = create!(Page::factory() { site: &site }).await?;

    assert!(
        update!(site {
            primary_domain_id: 999_u64
        })
        .await
        .is_err()
    );
    assert!(
        update!(page {
            live_version_id: 999_u64
        })
        .await
        .is_err()
    );

    Ok(())
}
