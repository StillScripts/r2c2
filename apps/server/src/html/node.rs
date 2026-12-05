use std::future::Future;

use laravel::process::Process;
use laravel::time::ToSpan;
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The parts of the pipeline that stay in `packages/html` under Node (ADR-027): Tailwind, and
/// the html-validate structure rules. The app calls them through [`NodeProcess`]; tests replay
/// them.
pub trait NodePipeline: Sync {
    /// The classes in `classes` that compile to nothing under the theme.
    fn invalid_classes(
        &self,
        theme_css: &str,
        classes: &[String],
    ) -> impl Future<Output = laravel::Result<Vec<String>>> + Send;

    /// The page's CSS: the theme plus `classes`.
    fn compile_css(&self, theme_css: &str, classes: &[String]) -> impl Future<Output = laravel::Result<String>> + Send;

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

/// The entry in `packages/html` that answers one request, relative to the app's base path.
const PIPELINE_CLI: &str = "../../packages/html/src/pipeline-cli.ts";

/// Runs `packages/html/src/pipeline-cli.ts` once per request, with the request as JSON on stdin
/// and the answer as JSON on stdout. `vpx` runs the TypeScript directly.
#[derive(Clone, Debug)]
pub struct NodeProcess {
    command: Vec<String>,
}

impl Default for NodeProcess {
    fn default() -> Self {
        Self::new(["vpx", PIPELINE_CLI])
    }
}

#[derive(Serialize)]
#[serde(tag = "request", rename_all = "camelCase")]
enum Request<'a> {
    InvalidClasses { theme: &'a str, classes: &'a [String] },
    CompileCss { theme: &'a str, classes: &'a [String] },
    ValidateStructure { html: &'a str },
    ThemeProblem { theme: &'a str },
}

impl NodeProcess {
    /// A process started with `command`, such as `["vpx", "path/to/pipeline-cli.ts"]`.
    pub fn new(command: impl IntoIterator<Item = impl Into<String>>) -> Self {
        Self {
            command: command.into_iter().map(Into::into).collect(),
        }
    }

    async fn send<T: DeserializeOwned>(&self, request: Request<'_>) -> laravel::Result<T> {
        let input = serde_json::to_vec(&request).map_err(|error| laravel::Error::msg(error.to_string()))?;
        let result = Process::new(&self.command)
            .input(input)
            .timeout(30.seconds())
            .run()
            .await?
            .ensure_successful()
            .map_err(|failed| laravel::Error::msg(format!("packages/html failed: {failed}")))?;
        serde_json::from_slice(result.output_bytes()).map_err(|error| laravel::Error::msg(error.to_string()))
    }
}

impl NodePipeline for NodeProcess {
    async fn invalid_classes(&self, theme_css: &str, classes: &[String]) -> laravel::Result<Vec<String>> {
        self.send(Request::InvalidClasses {
            theme: theme_css,
            classes,
        })
        .await
    }

    async fn compile_css(&self, theme_css: &str, classes: &[String]) -> laravel::Result<String> {
        self.send(Request::CompileCss {
            theme: theme_css,
            classes,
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
