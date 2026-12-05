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

pub use changes::Change;
pub use check::{CheckedPage, MAX_PAGE_BYTES, UTILITY_WARNING_THRESHOLD, check_page, components};
pub use ids::{ID_ATTRIBUTE, assign_element_ids, assign_element_ids_with, random_id};
pub use node::{NodePipeline, StructureIssue};
pub use outline::{FormDefinition, FormField, PageOutline};
pub use problem::{Problem, ProblemKind, Severity};
pub use release::{HONEYPOT_FIELD, Release, ReleaseOptions, build_release, hash_content};
pub use sanitise::survives_sanitiser;

use lol_html::{RewriteStrSettings, rewrite_str};

fn rewrite(html: &str, settings: RewriteStrSettings) -> laravel::Result<String> {
    rewrite_str(html, settings).map_err(|error| laravel::Error::msg(error.to_string()))
}
