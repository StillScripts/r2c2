use app::models::{Form, Site};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_site_registers_each_form_name_once(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    create!(Form::factory() { site: &site, name: "contact" }).await?;

    let error = create!(Form::factory() { site: &site, name: "contact" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn two_sites_may_use_the_same_form_name(_app: Application) -> laravel::Result<()> {
    create!(Form::factory() { name: "contact" }).await?;
    create!(Form::factory() { name: "contact" }).await?;

    assert_eq!(Form::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_forms(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    create!(Form::factory() { site: &site }).await?;
    site.load(Site::forms).await?;
    assert_eq!(site.forms.len(), 1);

    site.delete().await?;

    assert_eq!(Form::query().count().await?, 0);

    Ok(())
}
