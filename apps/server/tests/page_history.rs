mod common;

use app::models::{Membership, Page, Release, Role, Site, User};
use common::Fixture;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// A user who is an editor on the fixture's site.
async fn editor(site: &Site) -> laravel::Result<User> {
    let user = User::factory().create().await?;
    user.sites()
        .attach((site, joined!(Membership { role: Role::Editor })))
        .await?;
    Ok(user)
}

#[laravel::test]
async fn a_member_sees_a_pages_history_newest_first(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    let user = editor(&fixture.site).await?;
    let version = fixture.version().await?;
    let Fixture { site, mut page, .. } = fixture;
    create!(Release::factory() {
        page_id: page.id,
        page_version_id: Some(version.id),
        user_id: Some(user.id),
        path: "/about",
    })
    .await?;
    page.set_live_version(Some(&version), &page.path.clone()).await?;
    create!(Release::factory() { page_id: page.id, path: "/about" }).await?;

    app.get(format!("/sites/{}/pages/{}", site.slug, page.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Page")
        .equals("site.slug", site.slug.as_str())
        .equals("page.slug", page.slug.as_str())
        .equals("page.live", true)
        .equals("page.live_path", page.path.as_str())
        .has_count("releases", 2)
        .equals("releases.0.version", Option::<String>::None)
        .equals("releases.0.by", Option::<String>::None)
        .equals("releases.1.version", version.hash.as_str())
        .equals("releases.1.title", version.title.as_str())
        .equals("releases.1.by", user.name.as_str())
        .equals("releases.1.path", "/about")
        .missing("releases.1.html");

    Ok(())
}

#[laravel::test]
async fn the_site_view_links_each_page_by_its_slug(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    let user = editor(&fixture.site).await?;

    app.get(format!("/sites/{}", fixture.site.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .equals("pages.0.slug", fixture.page.slug.as_str())
        .equals("pages.0.live_path", Option::<String>::None);

    Ok(())
}

#[laravel::test]
async fn a_non_member_or_another_sites_page_gets_a_404(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    let user = User::factory().create().await?;
    let elsewhere = create!(Page::factory() { slug: "elsewhere" }).await?;

    app.get(format!("/sites/{}/pages/{}", fixture.site.slug, fixture.page.slug))
        .acting_as(&user)
        .await
        .assert_not_found();

    let member = editor(&fixture.site).await?;
    for slug in [elsewhere.slug.as_str(), "no-such-page"] {
        app.get(format!("/sites/{}/pages/{slug}", fixture.site.slug))
            .acting_as(&member)
            .await
            .assert_not_found();
    }

    Ok(())
}

/// Answers in place of the pipeline Worker: every class compiles and the structure passes.
fn pipeline() -> HttpFake {
    client::fake()
        .with("pipeline.test/*", |request: &Request| {
            match request.data()["request"].as_str() {
                Some("invalidClasses" | "validateStructure") => json!([]),
                Some("compileCss") => json!(".p-4 { padding: 1rem; }"),
                Some("themeProblem") => Value::Null,
                other => panic!("unexpected request {other:?}"),
            }
        })
        .prevent_stray_requests()
}

#[laravel::test]
async fn a_member_previews_a_draft_on_the_sites_own_address(app: Application) -> laravel::Result<()> {
    let _pipeline = pipeline();
    let site = Site::factory().create().await?;
    let user = editor(&site).await?;
    let html = "<!doctype html>\n<html lang=\"en\">\n<head>\n<title>Home</title>\n</head>\n<body>\n<main class=\"p-4\"><h1>Home</h1></main>\n</body>\n</html>";
    let (page, _) = Page::create_draft(&site, "/", html, &app::html::PipelineWorker::configured())
        .await?
        .expect("saved");

    let response = app
        .get(format!("/sites/{}/pages/{}/preview", site.slug, page.slug))
        .acting_as(&user)
        .await;

    response
        .assert_found()
        .assert_redirect_contains(&format!("https://{}.localhost/_drafts/{}/", site.slug, page.slug));
    assert_eq!(Page::find_or_fail(page.id).await?.live_version_id, None);

    Ok(())
}

#[laravel::test]
async fn a_stranger_cant_preview_a_draft(app: Application) -> laravel::Result<()> {
    let fixture = Fixture::new().await?;
    let stranger = User::factory().create().await?;

    app.get(format!(
        "/sites/{}/pages/{}/preview",
        fixture.site.slug, fixture.page.slug
    ))
    .acting_as(&stranger)
    .await
    .assert_not_found();

    Ok(())
}
