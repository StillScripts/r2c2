mod allowlist;
mod changes;
mod check;
mod document;
mod ids;
mod node;
mod outline;
mod problem;
mod release;
mod sanitise;

pub use allowlist::MAX_PAGE_BYTES;
pub use changes::Change;
pub use check::{CheckedPage, check_page, components};
pub use ids::{assign_element_ids, assign_element_ids_with};
pub use node::{NodePipeline, StructureIssue};
pub use outline::{FormDefinition, FormField, PageOutline};
pub use problem::{Problem, ProblemKind, Severity};
pub use release::{Release, ReleaseOptions, build_release, hash_content};
pub use sanitise::survives_sanitiser;

use std::cell::Cell;

use lol_html::{RewriteStrSettings, element, rewrite_str};

fn rewrite(html: &str, settings: RewriteStrSettings) -> laravel::Result<String> {
    rewrite_str(html, settings).map_err(|error| laravel::Error::msg(error.to_string()))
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
fn has_tag(html: &str, tag: &str) -> laravel::Result<bool> {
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
