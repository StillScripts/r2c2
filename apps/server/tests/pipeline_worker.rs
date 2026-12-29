use app::html::{Pipeline, PipelineWorker, StructureIssue};
use laravel::http::client;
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
            .compile_css("", &["p-4".into()], "p { color: red }")
            .await
            .expect_err("an error");

        assert!(error.to_string().contains(body), "{error}");
    }

    Ok(())
}
