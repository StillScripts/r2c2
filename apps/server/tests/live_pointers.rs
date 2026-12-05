use app::models::{Domain, Page, PageVersion, Site, Stylesheet, Theme};
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn removing_the_primary_domain_clears_the_pointer(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let domain = create!(Domain::factory() { site: &site }).await?;
    update!(site {
        primary_domain_id: domain.id
    })
    .await?;

    domain.delete().await?;

    assert_eq!(Site::find_or_fail(site.id).await?.primary_domain_id, None);

    Ok(())
}

#[laravel::test]
async fn removing_the_live_version_clears_the_pointer(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let mut page = create!(Page::factory() { site: &site }).await?;
    let theme = create!(Theme::factory() { site: &site }).await?;
    let stylesheet = Stylesheet::factory().for_theme(&theme).create().await?;
    let version = PageVersion::factory().for_page(&page, &stylesheet).create().await?;
    update!(page {
        live_version_id: version.id
    })
    .await?;

    version.delete().await?;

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
