mod common;

use std::path::Path;

use app::importing::{ImportError, SiteFiles, import};
use app::models::{Page, Site, User};
use common::html::Replay;
use laravel::testing::prelude::*;

const THEME: &str = "@theme { --color-brand: #2f3bff; }";

fn page(title: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<title>{title}</title>\n</head>\n<body>\n<main class=\"p-4\"><h1>{title}</h1></main>\n</body>\n</html>"
    )
}

fn files(home: &str) -> SiteFiles {
    SiteFiles {
        theme: Some(THEME.into()),
        pages: vec![("/".into(), page(home)), ("/about".into(), page("About"))],
    }
}

fn pipeline() -> Replay {
    Replay {
        css: ".p-4 { padding: 1rem; }".into(),
        ..Replay::default()
    }
}

async fn pages(site: &Site) -> laravel::Result<Vec<Page>> {
    Page::query()
        .filter(Page::site_id.eq(site.id))
        .order_by(Page::path.asc())
        .get()
        .await
}

#[laravel::test]
async fn loads_the_theme_and_pages_as_drafts_and_again_over_them(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;

    import(&mut site, &files("Home"), None, &pipeline())
        .await?
        .expect("imported");
    import(&mut site, &files("Welcome"), None, &pipeline())
        .await?
        .expect("imported again");

    assert_eq!(Site::find_or_fail(site.id).await?.draft_css, THEME);
    let pages = pages(&site).await?;
    let found: Vec<_> = pages
        .iter()
        .map(|page| (page.path.as_str(), page.title.as_str()))
        .collect();
    assert_eq!(found, [("/", "Welcome"), ("/about", "About")]);
    assert!(pages.iter().all(|page| page.live_version_id.is_none()));

    Ok(())
}

#[laravel::test]
async fn publishes_every_page_as_the_publisher(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let owner = User::factory().create().await?;

    import(&mut site, &files("Home"), Some(&owner), &pipeline())
        .await?
        .expect("published");

    assert!(
        pages(&site)
            .await?
            .iter()
            .all(|page| page.live_path.as_deref() == Some(page.path.as_str()))
    );

    Ok(())
}

#[laravel::test]
async fn a_bad_theme_stops_before_any_page(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let broken = Replay {
        theme_problem: Some("Tailwind can't read it.".into()),
        ..pipeline()
    };

    let error = import(&mut site, &files("Home"), None, &broken)
        .await?
        .expect_err("refused");

    assert!(matches!(error, ImportError::Theme(_)));
    assert_eq!(error.to_string(), "theme.css wasn't saved:\n  Tailwind can't read it.");
    assert!(pages(&site).await?.is_empty());

    Ok(())
}

#[test]
fn reads_the_r2c2_site_folder() {
    let files = SiteFiles::read(Path::new("../../sites/r2c2")).expect("the folder");

    assert!(files.theme.is_some());
    let paths: Vec<_> = files.pages.iter().map(|(path, _)| path.as_str()).collect();
    assert_eq!(paths, ["/"]);
}

#[laravel::test]
async fn site_import_refuses_what_it_cant_do(app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;

    app.command_args(["site:import", "no-such-site", "../../sites/r2c2"])
        .await
        .assert_failed()
        .assert_error_output_contains("There's no site `no-such-site`.");
    app.command_args(["site:import", &site.slug, "no-such-folder"])
        .await
        .assert_failed()
        .assert_error_output_contains("Couldn't read no-such-folder");
    app.command_args(["site:import", &site.slug, "../../sites/r2c2", "--publish"])
        .await
        .assert_failed()
        .assert_error_output_contains("has no owner to publish as.");

    Ok(())
}
