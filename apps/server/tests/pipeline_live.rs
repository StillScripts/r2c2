//! Runs the real pipeline Worker, so these are ignored by default. Start it with
//! `vp run --filter pipeline dev`, then `cargo test --test pipeline_live -- --ignored`. Set
//! `LIVE_PIPELINE_URL` and `LIVE_PIPELINE_SECRET` to check a deployed Worker instead.

mod common;

use app::html::{Parts, PipelineWorker, ReleaseOptions, build_release, check_theme};
use common::html::css_url;
use common::parity::FIXTURES;
use laravel::testing::prelude::*;

fn live_app() -> Application {
    let url = std::env::var("LIVE_PIPELINE_URL").unwrap_or_else(|_| "http://localhost:8788".into());
    let secret = std::env::var("LIVE_PIPELINE_SECRET").unwrap_or_else(|_| "dev-pipeline-secret".into());
    app::testing::configure()
        .with_envs([("HTML_PIPELINE_URL", url), ("HTML_PIPELINE_SECRET", secret)])
        .create()
}

#[laravel::test(app = live_app)]
#[ignore = "needs the pipeline Worker running"]
async fn builds_the_r2c2_pages_like_packages_html(_app: Application) -> laravel::Result<()> {
    let pipeline = PipelineWorker::configured();

    let pages: Vec<_> = FIXTURES.releases.iter().filter(|case| case.theme == "r2c2").collect();
    assert!(!pages.is_empty());
    for case in pages {
        let options = ReleaseOptions {
            theme_css: &FIXTURES.themes[&case.theme],
            parts: &Parts::default(),
            held_media: None,
            path: "/",
            canonical_url: case.canonical_url.as_deref(),
            sitekey: case.sitekey.as_deref(),
            elements_url: &case.elements_url,
            css_url: &css_url,
        };

        let release = build_release(&case.draft, &options, &pipeline)
            .await?
            .expect("no problems");

        assert_eq!(Some(&release.css_hash), case.css_hash.as_ref());
        assert_eq!(Some(&release.hash), case.hash.as_ref());
    }

    Ok(())
}

#[laravel::test(app = live_app)]
#[ignore = "needs the pipeline Worker running"]
async fn checks_themes_through_tailwind(_app: Application) -> laravel::Result<()> {
    let pipeline = PipelineWorker::configured();

    assert_eq!(
        check_theme(include_str!("../../../sites/r2c2/theme.css"), &pipeline).await?,
        []
    );
    let problems = check_theme(".a { @apply nope; }", &pipeline).await?;
    assert_eq!(problems.len(), 1);
    assert!(problems[0].message.starts_with("The theme doesn't compile: "));

    Ok(())
}
