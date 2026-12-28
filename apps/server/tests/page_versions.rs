use app::html::{FormDefinition, FormField};
use app::models::{Page, PageVersion, Site, Stylesheet, User};
use laravel::db::{self, Json};
use laravel::model::create;
use laravel::testing::prelude::*;

mod common;

use common::Fixture;

#[laravel::test]
async fn a_version_keeps_its_outline(_app: Application) -> laravel::Result<()> {
    let Fixture { page, stylesheet, .. } = Fixture::new().await?;
    let forms = vec![FormDefinition {
        name: "contact".into(),
        fields: vec![FormField {
            name: "email".into(),
            kind: "email".into(),
            required: true,
            max_length: Some(254),
        }],
    }];

    let version = create!(PageVersion::factory().for_page(&page, &stylesheet) {
        forms: Json(forms.clone()),
    })
    .await?;

    let stored = PageVersion::find_or_fail(version.id).await?;
    assert_eq!(stored.forms.0, forms);
    assert_eq!(Site::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_page_stores_each_version_once(_app: Application) -> laravel::Result<()> {
    let Fixture { page, stylesheet, .. } = Fixture::new().await?;
    create!(PageVersion::factory().for_page(&page, &stylesheet) { hash: "abc123" }).await?;

    let error = create!(PageVersion::factory().for_page(&page, &stylesheet) { hash: "abc123" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn a_page_loads_its_versions_and_live_version(_app: Application) -> laravel::Result<()> {
    let Fixture {
        mut page, stylesheet, ..
    } = Fixture::new().await?;
    let live = PageVersion::factory().for_page(&page, &stylesheet).create().await?;
    PageVersion::factory().for_page(&page, &stylesheet).create().await?;
    page.set_live_version(Some(&live), "/").await?;

    page.load((Page::versions, Page::live_version)).await?;

    assert_eq!(page.versions.len(), 2);
    assert_eq!(page.live_version.as_ref().map(|version| version.id), Some(live.id));

    Ok(())
}

#[laravel::test]
async fn a_stylesheet_in_use_cannot_be_deleted(_app: Application) -> laravel::Result<()> {
    let Fixture { page, stylesheet, .. } = Fixture::new().await?;
    PageVersion::factory().for_page(&page, &stylesheet).create().await?;

    let id = stylesheet.id;
    assert!(stylesheet.delete().await.is_err());
    assert!(Stylesheet::find(id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn deleting_the_publisher_keeps_the_version(_app: Application) -> laravel::Result<()> {
    let Fixture { page, stylesheet, .. } = Fixture::new().await?;
    let user = User::factory().create().await?;
    let version = create!(PageVersion::factory().for_page(&page, &stylesheet) {
        user_id: user.id,
    })
    .await?;

    user.delete().await?;

    let version = PageVersion::find_or_fail(version.id).await?;
    assert_eq!(version.user_id, None);

    Ok(())
}

#[laravel::test]
async fn deleting_a_page_removes_its_versions(_app: Application) -> laravel::Result<()> {
    let Fixture { page, stylesheet, .. } = Fixture::new().await?;
    PageVersion::factory().for_page(&page, &stylesheet).create().await?;

    page.delete().await?;

    assert_eq!(PageVersion::query().count().await?, 0);

    Ok(())
}
