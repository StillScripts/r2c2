use std::fmt;
use std::sync::{Arc, RwLock};

use laravel::str::Str;
use lightningcss::error::{Error, ParserError};
use lightningcss::stylesheet::{ParserOptions, StyleSheet};
use schemars::JsonSchema;
use serde::Serialize;

use super::allowlist::MAX_THEME_BYTES;
use super::pipeline::Pipeline;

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

/// A design token a theme declares in `@theme`, such as `--color-brand: #2f3bff`.
#[derive(Clone, Debug, PartialEq, Serialize, JsonSchema)]
pub struct ThemeToken {
    pub name: String,
    pub value: String,
}

/// The tokens declared in the theme's `@theme` blocks, in order, without the `initial` resets
/// that clear Tailwind's defaults.
pub fn theme_tokens(theme_css: &str) -> Vec<ThemeToken> {
    let css = without_comments(theme_css);
    let mut tokens = Vec::new();
    let mut rest = css.as_str();
    while let Some(start) = rest.find("@theme") {
        rest = &rest[start + "@theme".len()..];
        let Some(open) = rest.find('{') else { break };
        let body = &rest[open + 1..];
        let end = block_end(body);
        tokens.extend(body[..end].split(';').filter_map(|declaration| {
            let (name, value) = declaration.split_once(':')?;
            let (name, value) = (name.trim(), value.trim());
            (name.starts_with("--") && !name.contains('*') && value != "initial").then(|| ThemeToken {
                name: name.into(),
                value: value.squish(),
            })
        }));
        rest = &body[end..];
    }
    tokens
}

/// Where the block whose body starts `body` closes, or its end if it never does.
fn block_end(body: &str) -> usize {
    let mut depth = 0usize;
    for (index, c) in body.char_indices() {
        match c {
            '{' => depth += 1,
            '}' if depth == 0 => return index,
            '}' => depth -= 1,
            _ => {}
        }
    }
    body.len()
}

fn without_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        rest = rest[start + 2..]
            .find("*/")
            .map_or("", |end| &rest[start + 2 + end + 2..]);
    }
    out.push_str(rest);
    out
}

/// Every problem with a theme (`sites.draft_css`) before it's saved (spec 7.4): over the size
/// limit, the CSS syntax errors `lightningcss` recovers from, and, when the syntax is clean,
/// whether Tailwind compiles it (`themeProblem` in `packages/html`).
pub async fn check_theme(theme_css: &str, pipeline: &impl Pipeline) -> laravel::Result<Vec<ThemeProblem>> {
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

    Ok(pipeline
        .theme_problem(theme_css)
        .await?
        .map(|message| ThemeProblem { line: None, message })
        .into_iter()
        .collect())
}

/// At-rules `lightningcss` doesn't know, such as `@theme` and `@utility`, are left to Tailwind.
fn syntax_problems(theme_css: &str) -> Vec<ThemeProblem> {
    let warnings = Arc::new(RwLock::new(Vec::new()));
    let options = ParserOptions {
        error_recovery: true,
        warnings: Some(Arc::clone(&warnings)),
        ..ParserOptions::default()
    };
    let fatal = StyleSheet::parse(theme_css, options).err();

    let warnings = warnings.read().unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut problems: Vec<ThemeProblem> = warnings
        .iter()
        .filter(|warning| !matches!(warning.kind, ParserError::AtRuleInvalid(_)))
        .chain(fatal.as_ref())
        .map(syntax_problem)
        .collect();
    problems.sort_by_key(|problem| problem.line);
    problems
}

fn syntax_problem(error: &Error<ParserError>) -> ThemeProblem {
    ThemeProblem {
        line: error.loc.as_ref().map(|loc| u64::from(loc.line) + 1),
        message: format!("The theme isn't valid CSS: {}.", error.kind),
    }
}
