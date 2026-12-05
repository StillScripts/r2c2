use std::fmt;
use std::sync::{Arc, RwLock};

use lightningcss::error::ParserError;
use lightningcss::stylesheet::{ParserOptions, StyleSheet};

use super::allowlist::MAX_THEME_BYTES;
use super::node::NodePipeline;

/// Something stopping a site's theme from being saved.
#[derive(Clone, Debug, PartialEq)]
pub struct ThemeProblem {
    /// Where `lightningcss` found it. Tailwind's own errors have no line.
    pub line: Option<u64>,
    pub message: String,
}

impl fmt::Display for ThemeProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            Some(line) => write!(f, "Line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

/// Tailwind's directives, which `lightningcss` doesn't know but Tailwind reads.
const TAILWIND_AT_RULES: &[&str] = &[
    "apply",
    "config",
    "custom-variant",
    "plugin",
    "reference",
    "source",
    "theme",
    "utility",
    "variant",
];

/// Every problem with a theme (`sites.draft_css`) before it's saved (spec 7.4): over the size
/// limit, the CSS syntax errors `lightningcss` recovers from, and, when the syntax is clean,
/// whether Tailwind compiles it (`themeProblem` in `packages/html`).
pub async fn check_theme(theme_css: &str, node: &impl NodePipeline) -> laravel::Result<Vec<ThemeProblem>> {
    if theme_css.len() > MAX_THEME_BYTES {
        return Ok(vec![ThemeProblem {
            line: None,
            message: format!("The theme is over {} KB.", MAX_THEME_BYTES / 1024),
        }]);
    }

    let problems = syntax_problems(theme_css);
    if !problems.is_empty() {
        return Ok(problems);
    }

    Ok(node
        .theme_problem(theme_css)
        .await?
        .map(|message| ThemeProblem { line: None, message })
        .into_iter()
        .collect())
}

fn syntax_problems(theme_css: &str) -> Vec<ThemeProblem> {
    let warnings = Arc::new(RwLock::new(Vec::new()));
    let options = ParserOptions {
        error_recovery: true,
        warnings: Some(Arc::clone(&warnings)),
        ..ParserOptions::default()
    };
    let fatal = StyleSheet::parse(theme_css, options).err().map(|error| ThemeProblem {
        line: error.loc.map(|loc| u64::from(loc.line) + 1),
        message: format!("The theme isn't valid CSS: {}.", error.kind),
    });

    let warnings = warnings.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut problems: Vec<ThemeProblem> = warnings
        .iter()
        .filter(|warning| !matches!(&warning.kind, ParserError::AtRuleInvalid(name) if TAILWIND_AT_RULES.contains(&name.as_ref())))
        .map(|warning| ThemeProblem {
            line: warning.loc.as_ref().map(|loc| u64::from(loc.line) + 1),
            message: format!("The theme isn't valid CSS: {}.", warning.kind),
        })
        .chain(fatal)
        .collect();
    problems.sort_by_key(|problem| problem.line);
    problems
}
