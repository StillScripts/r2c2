//! Runs the real `packages/html` entry under Node (ADR-027), so it needs `vp install` first.

mod common;

use app::html::{NodePipeline, NodeProcess, ReleaseOptions, build_release, check_theme};
use app::models::{Page, Site};
use common::html::css_url;
use common::parity::FIXTURES;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn compiles_the_r2c2_pages_to_the_same_css_as_packages_html(_app: Application) -> laravel::Result<()> {
    let node = NodeProcess::configured();

    let pages: Vec<_> = FIXTURES.releases.iter().filter(|case| case.theme == "r2c2").collect();
    assert!(!pages.is_empty());
    for case in pages {
        let options = ReleaseOptions {
            theme_css: &FIXTURES.themes[&case.theme],
            canonical_url: case.canonical_url.as_deref(),
            sitekey: case.sitekey.as_deref(),
            elements_url: &case.elements_url,
            css_url: &css_url,
        };

        let release = build_release(&case.draft, &options, &node).await?.expect("no problems");

        assert_eq!(Some(&release.css_hash), case.css_hash.as_ref());
        assert_eq!(Some(&release.hash), case.hash.as_ref());
        assert_eq!(Some(&release.html), case.html.as_ref());
    }

    Ok(())
}

#[laravel::test]
async fn checks_themes_through_tailwind(_app: Application) -> laravel::Result<()> {
    let node = NodeProcess::configured();

    assert_eq!(
        check_theme(include_str!("../../../sites/r2c2/theme.css"), &node).await?,
        []
    );

    let problems = check_theme(".a { @apply nope; }", &node).await?;
    assert_eq!(problems.len(), 1);
    assert!(problems[0].message.starts_with("The theme doesn't compile: "));

    Ok(())
}

#[laravel::test]
async fn a_failed_request_is_an_error(_app: Application) -> laravel::Result<()> {
    let node = NodeProcess::new(["node", "-e", "process.exit(3)"]);

    assert!(node.theme_problem("").await.is_err());

    Ok(())
}

#[laravel::test]
async fn saves_the_r2c2_home_page_as_a_draft(_app: Application) -> laravel::Result<()> {
    let site = create!(Site::factory() {
        draft_css: include_str!("../../../sites/r2c2/theme.css"),
    })
    .await?;

    let (page, warnings) = Page::create_draft(
        &site,
        "/",
        include_str!("../../../sites/r2c2/index.html"),
        &NodeProcess::configured(),
    )
    .await?
    .expect("no errors");

    assert_eq!(warnings, []);
    assert!(!page.title.is_empty());
    assert!(page.draft_html.contains("data-r2c2-id="));

    Ok(())
}

/// The fenced ```{lang} block in the MCP instructions.
fn example(lang: &str) -> &'static str {
    let fence = format!("```{lang}\n");
    let start = app::mcp::INSTRUCTIONS.find(&fence).expect("an example") + fence.len();
    let rest = &app::mcp::INSTRUCTIONS[start..];
    &rest[..rest.find("```").expect("a closing fence")]
}

#[laravel::test]
async fn the_example_in_the_mcp_instructions_passes_the_checks(_app: Application) -> laravel::Result<()> {
    let node = NodeProcess::configured();
    let theme = example("css");

    assert_eq!(check_theme(theme, &node).await?, []);
    let site = create!(Site::factory() { draft_css: theme }).await?;
    let (_, warnings) = Page::create_draft(&site, "/", example("html"), &node)
        .await?
        .expect("no errors");
    assert_eq!(warnings, []);

    Ok(())
}
