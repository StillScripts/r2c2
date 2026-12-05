use std::future::Future;

use serde::{Deserialize, Serialize};

/// The parts of the pipeline that stay in `packages/html` under Node (ADR-027): Tailwind, and
/// the html-validate structure rules. The app calls them as a process; tests replay them.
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct StructureIssue {
    pub line: u64,
    pub rule: String,
    pub message: String,
}
