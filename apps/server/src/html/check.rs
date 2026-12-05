use std::cell::Cell;

use lol_html::{RewriteStrSettings, element};
use scraper::ElementRef;

use super::allowlist::{ALLOWED_TAGS, attribute_problem};
use super::document::Document;
use super::node::NodePipeline;
use super::outline::PageOutline;
use super::problem::{Problem, ProblemKind, Severity};
use super::rewrite;
use super::sanitise::survives_sanitiser;

pub const MAX_PAGE_BYTES: usize = 500 * 1024;

/// More utility classes than this on one element, with no component class, gets a warning.
pub const UTILITY_WARNING_THRESHOLD: usize = 8;

const GENERIC_LINK_TEXT: [&str; 4] = ["click here", "here", "read more", "link"];

/// A page that passed the house rules: its outline, and the warnings that don't block it.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedPage {
    pub outline: PageOutline,
    pub warnings: Vec<Problem>,
}

/// Runs the house rules in `packages/html/src/check.ts` on a draft against its site's theme.
/// A page with any error comes back as every problem, warnings included, in line order.
///
/// Unlike `check.ts`, the description is optional (spec 7.1), and a page that passed gets the
/// sanitiser check here too, so one call answers "can this be saved".
pub async fn check_page(
    html: &str,
    theme_css: &str,
    node: &impl NodePipeline,
) -> laravel::Result<Result<CheckedPage, Vec<Problem>>> {
    if html.len() > MAX_PAGE_BYTES {
        return Ok(Err(vec![page_problem(ProblemKind::PageSize)]));
    }

    let HouseRules {
        outline,
        mut problems,
        classes,
    } = house_rules(html, &components(theme_css))?;

    let mut unique: Vec<String> = Vec::new();
    for (_, class) in &classes {
        if !unique.contains(class) {
            unique.push(class.clone());
        }
    }
    let (invalid, structure) =
        tokio::try_join!(node.invalid_classes(theme_css, &unique), node.validate_structure(html))?;

    // A class the theme can't compile makes no CSS, so it can't break the page.
    problems.extend(
        classes
            .into_iter()
            .filter(|(_, class)| invalid.contains(class))
            .map(|(line, class)| Problem {
                line,
                kind: ProblemKind::UnknownClass { class },
            }),
    );
    problems.extend(structure.into_iter().map(|issue| Problem {
        line: issue.line,
        kind: ProblemKind::Structure {
            rule: issue.rule,
            message: issue.message,
        },
    }));

    if !has_errors(&problems) && !survives_sanitiser(html) {
        problems.push(page_problem(ProblemKind::Sanitiser));
    }
    problems.sort_by_key(|problem| problem.line);

    Ok(if has_errors(&problems) {
        Err(problems)
    } else {
        Ok(CheckedPage {
            outline,
            warnings: problems,
        })
    })
}

pub(super) fn has_errors(problems: &[Problem]) -> bool {
    problems
        .iter()
        .any(|problem| problem.kind.severity() == Severity::Error)
}

pub(super) fn page_problem(kind: ProblemKind) -> Problem {
    Problem { line: 1, kind }
}

/// The component classes a theme declares with `@utility`, in order.
pub fn components(theme_css: &str) -> Vec<String> {
    let mut components: Vec<String> = Vec::new();
    for (index, _) in theme_css.match_indices("@utility") {
        let rest = &theme_css[index + "@utility".len()..];
        let name_start = rest.trim_start();
        if name_start.len() == rest.len() {
            continue;
        }
        let name: String = name_start
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
            .collect();
        if !name.is_empty() && !components.contains(&name) {
            components.push(name);
        }
    }
    components
}

struct HouseRules {
    outline: PageOutline,
    problems: Vec<Problem>,
    /// Every class token on the page, with its line, apart from those already refused.
    classes: Vec<(u64, String)>,
}

/// The checks that need only the page. The parsed tree isn't `Send`, so it stays in here.
fn house_rules(html: &str, components: &[String]) -> laravel::Result<HouseRules> {
    let document = Document::parse(html);
    let mut problems = Vec::new();
    let mut classes = Vec::new();

    for element in document.html.root_element().descendent_elements() {
        let line = document.line(element);
        let mut problem = |kind| problems.push(Problem { line, kind });
        let tag = element.value().name();
        if !ALLOWED_TAGS.contains(&tag) {
            problem(ProblemKind::Tag { tag: tag.to_owned() });
            continue;
        }
        for (name, value) in element.value().attrs() {
            if let Some(kind) = attribute_problem(tag, name, value) {
                problem(kind);
            }
        }

        if tag == "img" && element.attr("alt").is_none_or(|alt| alt.trim().is_empty()) {
            problem(ProblemKind::ImageAlt);
        }
        if tag == "a" && GENERIC_LINK_TEXT.contains(&text(element).trim().to_lowercase().as_str()) {
            problem(ProblemKind::LinkText);
        }

        let tokens: Vec<&str> = element.attr("class").unwrap_or_default().split_whitespace().collect();
        for token in &tokens {
            if token.to_lowercase().contains("url(") {
                problem(ProblemKind::ClassUrl {
                    class: (*token).to_owned(),
                });
            } else {
                classes.push((line, (*token).to_owned()));
            }
        }
        if tokens.len() > UTILITY_WARNING_THRESHOLD && !tokens.iter().any(|token| components.iter().any(|c| c == token))
        {
            problem(ProblemKind::PreferComponents {
                count: tokens.len(),
                components: components.to_vec(),
            });
        }
    }

    // Publish adds the canonical URL, CSS and script to the head, so it must be written.
    if !has_head(html)? {
        problems.push(page_problem(ProblemKind::PageHead));
    }

    let outline = PageOutline::read(&document, &mut problems);
    Ok(HouseRules {
        outline,
        problems,
        classes,
    })
}

fn text(element: ElementRef) -> String {
    element.text().collect()
}

/// Whether the source has a `<head>` tag. html5ever adds one to every tree, so the tree can't say.
fn has_head(html: &str) -> laravel::Result<bool> {
    let found = Cell::new(false);
    rewrite(
        html,
        RewriteStrSettings::new().append_element_content_handler(element!("head", |_| {
            found.set(true);
            Ok(())
        })),
    )?;
    Ok(found.get())
}
