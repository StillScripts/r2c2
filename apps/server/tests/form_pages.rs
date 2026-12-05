use app::models::{Form, Page, Site};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_form_can_sit_on_several_pages(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let mut form = create!(Form::factory() { site: &site }).await?;
    let home = create!(Page::factory() { site: &site }).await?;
    let about = create!(Page::factory() { site: &site }).await?;

    form.pages().attach([&home, &about]).await?;
    form.load(Form::pages).await?;

    assert_eq!(form.pages.len(), 2);
    assert!(
        form.pages
            .iter()
            .all(|page| page.join.created_at <= laravel::now().into())
    );
    assert_eq!(home.forms().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_page_declares_a_form_once(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let form = create!(Form::factory() { site: &site }).await?;
    let page = create!(Page::factory() { site: &site }).await?;
    form.pages().attach(&page).await?;

    let error = form.pages().attach(&page).await.unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn deleting_a_page_retires_its_forms(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let form = create!(Form::factory() { site: &site }).await?;
    let page = create!(Page::factory() { site: &site }).await?;
    form.pages().attach(&page).await?;

    page.delete().await?;

    assert!(Form::find(form.id).await?.is_some());
    assert_eq!(form.pages().count().await?, 0);

    Ok(())
}
