use std::future::Future;

use laravel::http::client;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use crate::config::services::HtmlPipeline;

/// The parts of the pipeline that stay in `packages/html` (ADR-039): Tailwind, and the
/// html-validate structure rules. The app calls them through [`PipelineWorker`]; tests replay
/// them.
pub trait Pipeline: Sync {
    /// The classes in `classes` that compile to nothing under the theme.
    fn invalid_classes(
        &self,
        theme_css: &str,
        classes: &[String],
    ) -> impl Future<Output = laravel::Result<Vec<String>>> + Send;

    /// The page's CSS: the theme plus `classes`, then `page_css`, the page's own.
    fn compile_css(
        &self,
        theme_css: &str,
        classes: &[String],
        page_css: &str,
    ) -> impl Future<Output = laravel::Result<String>> + Send;

    /// html-validate's report on the page (`validateStructure` in `packages/html`).
    fn validate_structure(&self, html: &str) -> impl Future<Output = laravel::Result<Vec<StructureIssue>>> + Send;

    /// Why Tailwind can't use the theme (`themeProblem` in `packages/html`), or `None`.
    fn theme_problem(&self, theme_css: &str) -> impl Future<Output = laravel::Result<Option<String>>> + Send;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructureIssue {
    pub line: u64,
    pub rule: String,
    pub message: String,
}

/// The `apps/pipeline` Worker, which runs `packages/html`'s `respond()`: each request is POSTed
/// as JSON with the shared secret, and the answer comes back as JSON.
#[derive(Clone, Debug)]
pub struct PipelineWorker {
    url: String,
    secret: String,
}

#[derive(Serialize)]
#[serde(tag = "request", rename_all = "camelCase")]
enum Request<'a> {
    InvalidClasses {
        theme: &'a str,
        classes: &'a [String],
    },
    CompileCss {
        theme: &'a str,
        classes: &'a [String],
        css: &'a str,
    },
    ValidateStructure {
        html: &'a str,
    },
    ThemeProblem {
        theme: &'a str,
    },
}

impl PipelineWorker {
    /// The Worker at `HTML_PIPELINE_URL`, with `HTML_PIPELINE_SECRET` (`config::services::HtmlPipeline`).
    pub fn configured() -> Self {
        let config = laravel::config();
        let config = config.section::<HtmlPipeline>();
        Self {
            url: config.url.clone(),
            secret: config.secret.clone(),
        }
    }

    async fn send<T: DeserializeOwned>(&self, request: Request<'_>) -> laravel::Result<T> {
        Ok(client::post(&self.url)
            .token(&self.secret)
            .json(request)
            .ensure_successful()
            .await?
            .json()?)
    }
}

impl Pipeline for PipelineWorker {
    async fn invalid_classes(&self, theme_css: &str, classes: &[String]) -> laravel::Result<Vec<String>> {
        self.send(Request::InvalidClasses {
            theme: theme_css,
            classes,
        })
        .await
    }

    async fn compile_css(&self, theme_css: &str, classes: &[String], page_css: &str) -> laravel::Result<String> {
        self.send(Request::CompileCss {
            theme: theme_css,
            classes,
            css: page_css,
        })
        .await
    }

    async fn validate_structure(&self, html: &str) -> laravel::Result<Vec<StructureIssue>> {
        self.send(Request::ValidateStructure { html }).await
    }

    async fn theme_problem(&self, theme_css: &str) -> laravel::Result<Option<String>> {
        self.send(Request::ThemeProblem { theme: theme_css }).await
    }
}
