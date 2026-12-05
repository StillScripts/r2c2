//! Runs the real `packages/html` entry under Node (ADR-027), so it needs `vp install` first.

use std::collections::HashMap;

use app::html::{NodePipeline, NodeProcess, ReleaseOptions, build_release, check_theme};
use laravel::testing::prelude::*;
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    themes: HashMap<String, String>,
    releases: Vec<ReleaseCase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseCase {
    draft: String,
    theme: String,
    canonical_url: Option<String>,
    sitekey: Option<String>,
    elements_url: String,
    html: Option<String>,
    hash: Option<String>,
    css_hash: Option<String>,
}

fn css_url(hash: &str) -> String {
    format!("/assets/{hash}.css")
}

#[laravel::test]
async fn compiles_the_r2c2_pages_to_the_same_css_as_packages_html(_app: Application) -> laravel::Result<()> {
    let fixtures: Fixtures = serde_json::from_str(include_str!("fixtures/html-parity.json")).expect("valid fixtures");
    let node = NodeProcess::default();

    let pages: Vec<&ReleaseCase> = fixtures.releases.iter().filter(|case| case.theme == "r2c2").collect();
    assert!(!pages.is_empty());
    for case in pages {
        let options = ReleaseOptions {
            theme_css: &fixtures.themes[&case.theme],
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
    let node = NodeProcess::default();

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
