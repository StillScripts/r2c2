use app::models::{Domain, Site};
use laravel::db;
use laravel::model::{create, update};
use laravel::testing::prelude::*;

#[laravel::test]
async fn two_domains_cannot_share_a_hostname(_app: Application) -> laravel::Result<()> {
    create!(Domain::factory() { hostname: "bakery.example.com" }).await?;

    let error = create!(Domain::factory() { hostname: "bakery.example.com" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn a_site_loads_its_domains_and_primary_domain(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let primary = create!(Domain::factory() { site: &site }).await?;
    create!(Domain::factory() { site: &site }).await?;
    update!(site {
        primary_domain_id: primary.id
    })
    .await?;

    site.load((Site::domains, Site::primary_domain)).await?;

    assert_eq!(site.domains.len(), 2);
    assert_eq!(site.primary_domain.as_ref().map(|domain| domain.id), Some(primary.id));

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_domains(_app: Application) -> laravel::Result<()> {
    let domain = Domain::factory().create().await?;

    Site::find_or_fail(domain.site_id).await?.delete().await?;

    assert!(Domain::find(domain.id).await?.is_none());

    Ok(())
}
