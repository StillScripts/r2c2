mod common;

use app::html::{Problem, ProblemKind, StructureIssue};
use app::models::{DraftError, MAX_PATH_LENGTH, Page, Site};
use common::html::Replay;
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

const HOME: &str = r#"<!doctype html>
<html>
<head>
<title>Harbour Bakery</title>
<meta name="description" content="Bread by the water.">
</head>
<body>
<main class="p-4"><h1>Fresh bread</h1></main>
</body>
</html>"#;

/// Saves a new page that the checks pass.
async fn saved(site: &Site, path: &str, html: &str, node: &Replay) -> laravel::Result<(Page, Vec<Problem>)> {
    Ok(Page::create_draft(site, path, html, node).await?.expect("saved"))
}

#[test]
fn a_path_is_slash_or_kebab_case_segments() {
    for (input, path) in [
        ("/", "/"),
        ("/about", "/about"),
        (" /About-Us/ ", "/about-us"),
        ("about", "/about"),
        ("/services/teeth-whitening", "/services/teeth-whitening"),
        ("//team//", "/team"),
    ] {
        assert_eq!(Page::parse_path(input).as_deref(), Some(path), "{input:?}");
    }

    let too_long = format!("/{}", "a".repeat(MAX_PATH_LENGTH));
    for input in [
        "/about us",
        "/about_us",
        "/-about",
        "/about-",
        "/a--b",
        "/a/../b",
        "/caf%C3%A9",
        "/%61bout",
        "/%zz",
        too_long.as_str(),
    ] {
        assert_eq!(Page::parse_path(input), None, "{input:?}");
    }
}

#[laravel::test]
async fn a_new_draft_gets_element_ids_and_its_title_and_description(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;

    let (page, warnings) = saved(&site, "/", HOME, &Replay::default()).await?;

    assert_eq!(warnings, []);
    let page = Page::find_or_fail(page.id).await?;
    assert_eq!(page.site_id, site.id);
    assert_eq!(page.path, "/");
    assert_eq!(page.title, "Harbour Bakery");
    assert_eq!(page.slug, "harbour-bakery");
    assert_eq!(page.description.as_deref(), Some("Bread by the water."));
    assert_eq!(page.draft_html.matches("data-r2c2-id=").count(), 2);
    assert!(page.draft_html.contains("<title>Harbour Bakery</title>"));

    Ok(())
}

#[laravel::test]
async fn a_draft_with_errors_is_refused(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let html = HOME.replace("<h1>Fresh bread</h1>", r#"<img src="/assets/a.png">"#);

    let error = Page::create_draft(&site, "/", &html, &Replay::default())
        .await?
        .unwrap_err();

    assert_eq!(
        error,
        DraftError::Problems(vec![Problem {
            line: 8,
            kind: ProblemKind::ImageAlt
        }])
    );
    assert_eq!(Page::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn warnings_come_back_with_the_saved_draft(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let node = Replay {
        invalid_classes: vec!["p-4".into()],
        ..Replay::default()
    };

    let (_, warnings) = saved(&site, "/", HOME, &node).await?;

    assert_eq!(
        warnings,
        [Problem {
            line: 8,
            kind: ProblemKind::UnknownClass { class: "p-4".into() }
        }]
    );

    Ok(())
}

#[laravel::test]
async fn a_page_gets_a_free_slug_from_its_title(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let node = Replay::default();
    let titled = |title: &str| HOME.replace("Harbour Bakery", title);

    let (mut about, _) = saved(&site, "/about", &titled("About us"), &node).await?;
    let (second, _) = saved(&site, "/about-2", &titled("About Us!"), &node).await?;
    about
        .save_draft(&site.draft_css, Some(&titled("Our story")), None, &node)
        .await?
        .expect("saved");
    let (third, _) = saved(&site, "/about-3", &titled("About us"), &node).await?;
    let (untitled, _) = saved(&site, "/symbols", &titled("!!!"), &node).await?;

    assert_eq!(about.slug, "about-us");
    assert_eq!(second.slug, "about-us-2");
    assert_eq!(third.slug, "about-us-3");
    assert_eq!(untitled.slug, "page");

    Ok(())
}

#[laravel::test]
async fn a_bad_or_taken_path_is_refused(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let node = Replay::default();
    saved(&site, "/", HOME, &node).await?;

    let other = HOME.replace("Harbour Bakery", "Our Story");
    assert_eq!(
        Page::create_draft(&site, "/", &other, &node).await?.unwrap_err(),
        DraftError::PathTaken
    );
    assert_eq!(
        Page::create_draft(&site, "/About Us", HOME, &node).await?.unwrap_err(),
        DraftError::BadPath
    );

    let another = Site::factory().create().await?;
    saved(&another, "/", HOME, &node).await?;

    Ok(())
}

#[laravel::test]
async fn saving_a_draft_keeps_its_ids_and_refreshes_its_title(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let node = Replay::default();
    let (mut page, _) = saved(&site, "/", HOME, &node).await?;
    let edited = page
        .draft_html
        .replace("Harbour Bakery", "Harbour Bakehouse")
        .replace("</main>", "<p>Open daily</p></main>");

    let warnings = page
        .save_draft(&site.draft_css, Some(&edited), None, &node)
        .await?
        .expect("saved");

    assert_eq!(warnings, []);
    let saved = Page::find_or_fail(page.id).await?;
    assert_eq!(saved.title, "Harbour Bakehouse");
    assert_eq!(saved.slug, "harbour-bakery");
    assert_eq!(saved.path, "/");
    assert_eq!(saved.draft_html.matches("data-r2c2-id=").count(), 3);
    assert!(saved.draft_html.starts_with(&edited[..edited.find("<p>").unwrap()]));

    Ok(())
}

#[laravel::test]
async fn a_page_can_move_to_a_free_path(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let node = Replay::default();
    let (mut page, _) = saved(&site, "/", HOME, &node).await?;
    let other = HOME.replace("Harbour Bakery", "Our Story");
    saved(&site, "/story", &other, &node).await?;

    assert_eq!(
        page.save_draft(&site.draft_css, None, Some("/story"), &node)
            .await?
            .unwrap_err(),
        DraftError::PathTaken
    );
    page.save_draft(&site.draft_css, None, Some("/bakery"), &node)
        .await?
        .expect("moved");

    let saved = Page::find_or_fail(page.id).await?;
    assert_eq!(saved.path, "/bakery");
    assert_eq!(saved.draft_html, page.draft_html);

    Ok(())
}

#[laravel::test]
async fn a_refused_draft_leaves_the_page_alone(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let (mut page, _) = saved(&site, "/", HOME, &Replay::default()).await?;
    let node = Replay {
        structure: vec![StructureIssue {
            line: 8,
            rule: "no-dup-id".into(),
            message: "Duplicate id".into(),
        }],
        ..Replay::default()
    };

    let error = page
        .save_draft(&site.draft_css, Some(HOME), Some("/home"), &node)
        .await?
        .unwrap_err();

    assert!(matches!(error, DraftError::Problems(_)));
    let saved = Page::find_or_fail(page.id).await?;
    assert_eq!(saved.path, "/");
    assert_eq!(saved.draft_html, page.draft_html);

    Ok(())
}

#[laravel::test]
async fn a_page_takes_its_slug_from_its_title(_app: Application) -> laravel::Result<()> {
    let page = create!(Page::factory() { title: "About Us" }).await?;

    assert_eq!(page.slug, "about-us");
    assert_eq!(page.live_version_id, None);

    Ok(())
}

#[laravel::test]
async fn pages_on_a_site_have_their_own_slugs(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    create!(Page::factory() { site: &site, slug: "about" }).await?;

    let error = create!(Page::factory() { site: &site, slug: "about" })
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn pages_on_a_site_have_their_own_paths(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    create!(Page::factory() { site: &site, path: "/" }).await?;

    let error = create!(Page::factory() { site: &site, path: "/" }).await.unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn two_sites_may_reuse_a_slug_and_path(_app: Application) -> laravel::Result<()> {
    create!(Page::factory() { slug: "home", path: "/" }).await?;
    create!(Page::factory() { slug: "home", path: "/" }).await?;

    assert_eq!(Page::query().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_pages(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    create!(Page::factory() { site: &site }).await?;
    site.load(Site::pages).await?;
    assert_eq!(site.pages.len(), 1);

    site.delete().await?;

    assert_eq!(Page::query().count().await?, 0);

    Ok(())
}
