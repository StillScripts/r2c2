use std::collections::HashSet;

use super::allowlist::{ALLOWED_TAGS, MAX_PAGE_BYTES, STYLE_TAG, attribute_problem};
use super::css::{PageCss, read_style_attribute, read_style_block};
use super::document::Document;
use super::outline::PageOutline;
use super::parts::{Filled, Parts};
use super::pipeline::Pipeline;
use super::problem::{Problem, ProblemKind, Severity};
use lol_html::errors::RewritingError;

use super::ids::assign_element_ids;
use super::sanitise::survives;
use super::{has_tag, rewrite_failed, unique};

/// More utility classes than this on one element, with no component class, gets a warning.
const UTILITY_WARNING_THRESHOLD: usize = 8;

const GENERIC_LINK_TEXT: [&str; 4] = ["click here", "here", "read more", "link"];

/// A page that passed the house rules: its outline, and the warnings that don't block it.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedPage {
    pub outline: PageOutline,
    pub warnings: Vec<Problem>,
}

/// A draft that passed the house rules, with its element ids assigned (ADR-005), ready to save.
#[derive(Clone, Debug, PartialEq)]
pub struct CheckedDraft {
    pub draft_with_ids: String,
    pub outline: PageOutline,
    pub warnings: Vec<Problem>,
}

/// Saving a draft (spec 8.1): the house rules on the page with its `parts` filled in, then element
/// ids for a page that passed. The draft itself keeps its `<site-part>` tags.
pub async fn check_draft(
    html: &str,
    parts: &Parts,
    theme_css: &str,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<CheckedDraft, Vec<Problem>>> {
    match parts.fill(html)? {
        Ok(filled) => check_filled(html, &filled, theme_css, pipeline).await,
        Err(problems) => Ok(Err(problems)),
    }
}

/// `check_draft` for a draft whose parts are already `filled` in.
pub(super) async fn check_filled(
    html: &str,
    filled: &Filled,
    theme_css: &str,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<CheckedDraft, Vec<Problem>>> {
    Ok(match check_page(&filled.html, theme_css, pipeline).await? {
        Ok(CheckedPage { outline, warnings }) => Ok(CheckedDraft {
            draft_with_ids: assign_element_ids(html)?,
            outline,
            warnings: filled.locate(warnings),
        }),
        Err(problems) => Err(filled.locate(problems)),
    })
}

/// Runs the house rules in `packages/html/src/check.ts` on a draft against its site's theme.
/// A page with any error comes back as every problem, warnings included, in line order.
///
/// Unlike `check.ts`, the description is optional (spec 7.1), the honeypot's field name is refused
/// here rather than at publish, and a page the house rules pass gets the sanitiser check too.
pub async fn check_page(
    html: &str,
    theme_css: &str,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<CheckedPage, Vec<Problem>>> {
    if html.len() > MAX_PAGE_BYTES {
        return Ok(Err(vec![page_problem(ProblemKind::PageSize)]));
    }

    let HouseRules {
        outline,
        mut problems,
        classes,
    } = house_rules(html, &components(theme_css))?;

    let unique = unique(classes.iter().map(|(_, class)| class.as_str()));
    let (invalid, structure) = tokio::try_join!(
        pipeline.invalid_classes(theme_css, &unique),
        pipeline.validate_structure(html)
    )?;
    let invalid: HashSet<String> = invalid.into_iter().collect();

    // A class the theme can't compile makes no CSS, so it can't break the page.
    problems.extend(
        classes
            .into_iter()
            .filter(|(_, class)| invalid.contains(class))
            .map(|(line, class)| Problem::new(line, ProblemKind::UnknownClass { class })),
    );
    problems.extend(structure.into_iter().map(|issue| {
        Problem::new(
            issue.line,
            ProblemKind::Structure {
                rule: issue.rule,
                message: issue.message,
            },
        )
    }));

    Problem::sort(&mut problems);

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
    Problem::new(1, kind)
}

/// The component classes a theme declares with `@utility`, in order.
pub fn components(theme_css: &str) -> Vec<String> {
    unique(theme_css.match_indices("@utility").filter_map(|(index, _)| {
        let rest = &theme_css[index + "@utility".len()..];
        let name = rest.trim_start();
        let end = name
            .find(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '_' | '-')))
            .unwrap_or(name.len());
        (name.len() < rest.len() && end > 0).then(|| &name[..end])
    }))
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
    let mut own_classes = HashSet::new();

    for element in document.html.root_element().descendent_elements() {
        let line = document.line(element);
        let mut problem = |kind| problems.push(Problem::new(line, kind));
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

        if tag == STYLE_TAG {
            let PageCss {
                problems: found,
                classes,
                ..
            } = read_style_block(&element.text().collect::<String>());
            problems.extend(found.into_iter().map(|problem| Problem {
                line: line + problem.line - 1,
                ..problem
            }));
            own_classes.extend(classes);
            continue;
        }
        if let Some(style) = element.attr("style") {
            for found in read_style_attribute(style).problems {
                problem(found.kind);
            }
        }

        if tag == "img" && element.attr("alt").is_none_or(|alt| alt.trim().is_empty()) {
            problem(ProblemKind::ImageAlt);
        }
        if tag == "a" && GENERIC_LINK_TEXT.contains(&element.text().collect::<String>().trim().to_lowercase().as_str())
        {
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

    // Tailwind can't know a class the page's own CSS defines.
    classes.retain(|(_, class)| !own_classes.contains(class));

    // Publish adds the canonical URL, CSS and script to the head, so it must be written.
    match has_tag(html, "head") {
        Ok(true) => {}
        Ok(false) => problems.push(page_problem(ProblemKind::PageHead)),
        Err(RewritingError::ParsingAmbiguity(_)) => problems.push(page_problem(ProblemKind::AmbiguousMarkup)),
        Err(error) => return Err(rewrite_failed(error)),
    }

    let outline = PageOutline::read(&document, &mut problems);
    if !has_errors(&problems) && !survives(html, &document.html) {
        problems.push(page_problem(ProblemKind::Sanitiser));
    }
    Ok(HouseRules {
        outline,
        problems,
        classes,
    })
}
