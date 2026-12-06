mod common;

use app::html::{Pipeline, PipelineWorker, StructureIssue, check_theme};
use app::models::{Page, Site};
use common::html::Replay;
use laravel::http::client;
use laravel::model::create;
use laravel::str::Str;
use laravel::testing::prelude::*;
use serde_json::json;

#[laravel::test]
async fn sends_each_request_to_the_worker_with_the_secret(_app: Application) -> laravel::Result<()> {
    let http = client::fake()
        .with(
            "pipeline.test/*",
            json!([{ "line": 3, "rule": "heading-level", "message": "Heading level skipped." }]),
        )
        .prevent_stray_requests();

    let issues = PipelineWorker::configured()
        .validate_structure("<h1>A</h1><h3>B</h3>")
        .await?;

    assert_eq!(
        issues,
        [StructureIssue {
            line: 3,
            rule: "heading-level".into(),
            message: "Heading level skipped.".into(),
        }]
    );
    http.assert_sent(|request| {
        request.has_header("authorization", "Bearer test-secret")
            && request.data() == json!({ "request": "validateStructure", "html": "<h1>A</h1><h3>B</h3>" })
    });

    Ok(())
}

#[laravel::test]
async fn a_refused_or_failed_request_is_an_error(_app: Application) -> laravel::Result<()> {
    for (status, body) in [(401, "Unauthorised"), (500, "Tailwind threw")] {
        let _http = client::fake()
            .with("pipeline.test/*", client::response().status(status).body(body))
            .prevent_stray_requests();

        let error = PipelineWorker::configured()
            .compile_css("", &["p-4".into()])
            .await
            .expect_err("an error");

        assert!(error.to_string().contains(body), "{error}");
    }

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
        &Replay::default(),
    )
    .await?
    .expect("no errors");

    assert_eq!(warnings, []);
    assert!(!page.title.is_empty());
    assert!(page.draft_html.contains("data-r2c2-id="));

    Ok(())
}

/// The fenced ```{lang} block in the MCP instructions. apps/pipeline's tests check the same
/// example against Tailwind and html-validate.
fn example(lang: &str) -> &'static str {
    app::mcp::INSTRUCTIONS.between_first(&format!("```{lang}\n"), "```")
}

#[laravel::test]
async fn the_example_in_the_mcp_instructions_passes_the_checks(_app: Application) -> laravel::Result<()> {
    let theme = example("css");

    assert_eq!(check_theme(theme, &Replay::default()).await?, []);
    let site = create!(Site::factory() { draft_css: theme }).await?;
    let (_, warnings) = Page::create_draft(&site, "/", example("html"), &Replay::default())
        .await?
        .expect("no errors");
    assert_eq!(warnings, []);

    Ok(())
}
