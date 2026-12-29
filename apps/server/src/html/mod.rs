mod allowlist;
mod changes;
mod check;
mod css;
mod document;
mod ids;
mod media;
mod outline;
mod parts;
mod pipeline;
mod problem;
mod release;
mod sanitise;
mod theme;

pub use allowlist::{ASSETS_PREFIX, MAX_PAGE_BYTES, MAX_THEME_BYTES, PART_TAG_START};
pub use changes::Change;
pub use check::{CheckedDraft, CheckedPage, check_draft, check_page, components};
pub use ids::{assign_element_ids, assign_element_ids_with};
pub use media::media_urls;
pub(crate) use outline::is_form_name;
pub use outline::{FormDefinition, FormField, PageOutline};
pub use parts::{CheckedPart, Filled, Parts, check_part, is_part_name, part_names};
pub use pipeline::{Pipeline, PipelineWorker, StructureIssue};
pub use problem::{Problem, ProblemKind, Severity};
pub use release::{Release, ReleaseOptions, build_release, hash_bytes, hash_content};
pub use sanitise::survives_sanitiser;
pub use theme::{ThemeProblem, ThemeToken, check_theme, theme_tokens};

use std::cell::Cell;

use lol_html::errors::RewritingError;
use lol_html::{RewriteStrSettings, element, rewrite_str};

fn rewrite(html: &str, settings: RewriteStrSettings) -> Result<String, RewritingError> {
    rewrite_str(html, settings)
}

/// A rewrite that failed on a page the checks passed, which they make unexpected.
fn rewrite_failed(error: RewritingError) -> laravel::Error {
    laravel::Error::msg(error.to_string())
}

/// `items` without repeats, in first-seen order.
fn unique<'a>(items: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    items
        .into_iter()
        .filter(|item| seen.insert(*item))
        .map(str::to_owned)
        .collect()
}

/// Whether the source has a `<tag>`. html5ever adds `<head>` and `<body>` to every tree, so the
/// tree can't say.
fn has_tag(html: &str, tag: &str) -> Result<bool, RewritingError> {
    let found = Cell::new(false);
    rewrite(
        html,
        RewriteStrSettings::new().append_element_content_handler(element!(tag, |_| {
            found.set(true);
            Ok(())
        })),
    )?;
    Ok(found.get())
}
