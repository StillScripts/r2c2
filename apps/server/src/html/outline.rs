use std::sync::LazyLock;

use scraper::{ElementRef, Selector};
use serde::{Deserialize, Serialize};

use super::document::Document;
use super::problem::{Problem, ProblemKind};

/// What the app knows about a page beyond its HTML, parsed out of that HTML.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PageOutline {
    pub title: String,
    pub description: Option<String>,
    pub forms: Vec<FormDefinition>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormDefinition {
    pub name: String,
    pub fields: Vec<FormField>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FormField {
    pub name: String,
    /// The HTML `type`, or the tag name for `textarea` and `select`.
    pub kind: String,
    pub required: bool,
    pub max_length: Option<u32>,
}

static TITLE: LazyLock<Selector> = LazyLock::new(|| selector("title"));
static DESCRIPTION: LazyLock<Selector> = LazyLock::new(|| selector(r#"meta[name="description"]"#));
static SITE_FORM: LazyLock<Selector> = LazyLock::new(|| selector("site-form"));

const IGNORED_INPUTS: [&str; 5] = ["submit", "reset", "button", "image", "hidden"];

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("a valid selector")
}

impl PageOutline {
    /// Reads the outline out of `html`, or returns every problem found, in line order.
    ///
    /// Forms follow `packages/html/src/forms.ts`, so both pipelines agree on what a page declares.
    pub fn parse(html: &str) -> Result<Self, Vec<Problem>> {
        let document = Document::parse(html);
        let mut problems = Vec::new();

        let titles: Vec<String> = document
            .html
            .select(&TITLE)
            .map(|title| title.text().collect())
            .collect();
        let title = match titles.as_slice() {
            [title] if !title.trim().is_empty() => title.trim().to_owned(),
            _ => {
                problems.push(Problem {
                    line: 1,
                    kind: ProblemKind::PageTitle,
                });
                String::new()
            }
        };

        let descriptions: Vec<ElementRef> = document.html.select(&DESCRIPTION).collect();
        let content = |meta: &ElementRef| meta.attr("content").unwrap_or_default().trim().to_owned();
        let description = match descriptions.as_slice() {
            [] => None,
            [meta] if !content(meta).is_empty() => Some(content(meta)),
            [meta] | [_, meta, ..] => {
                problems.push(Problem {
                    line: document.line(*meta),
                    kind: ProblemKind::PageDescription,
                });
                None
            }
        };

        let forms = forms_in(&document, &mut problems);

        if problems.is_empty() {
            Ok(Self {
                title,
                description,
                forms,
            })
        } else {
            problems.sort_by_key(|problem| problem.line);
            Err(problems)
        }
    }
}

fn forms_in(document: &Document, problems: &mut Vec<Problem>) -> Vec<FormDefinition> {
    let mut forms: Vec<FormDefinition> = Vec::new();
    let mut problem = |element: ElementRef, kind| {
        problems.push(Problem {
            line: document.line(element),
            kind,
        })
    };

    for form in document.html.select(&SITE_FORM) {
        let name = form.attr("name").map(str::trim).unwrap_or_default();
        let duplicate = forms.iter().any(|existing| existing.name == name);
        if name.is_empty() {
            problem(form, ProblemKind::FormWithoutName);
        } else if !is_form_name(name) {
            problem(form, ProblemKind::FormName);
        } else if duplicate {
            problem(form, ProblemKind::DuplicateForm { form: name.to_owned() });
        }

        let mut fields: Vec<FormField> = Vec::new();
        for element in form.descendants().filter_map(ElementRef::wrap) {
            let Some(field) = field(element) else { continue };
            if field.name.is_empty() {
                problem(element, ProblemKind::FieldWithoutName);
            } else if fields.iter().any(|existing| existing.name == field.name) {
                problem(element, ProblemKind::DuplicateField { field: field.name });
            } else {
                fields.push(field);
            }
        }

        // Like forms.ts, a badly named form still counts, so a second one is a duplicate.
        if !name.is_empty() && !duplicate {
            forms.push(FormDefinition {
                name: name.to_owned(),
                fields,
            });
        }
    }

    forms
}

fn field(element: ElementRef) -> Option<FormField> {
    let tag = element.value().name();
    let kind = match tag {
        "input" => element.attr("type").unwrap_or("text"),
        "textarea" | "select" => tag,
        _ => return None,
    };
    if IGNORED_INPUTS.contains(&kind) {
        return None;
    }

    Some(FormField {
        name: element.attr("name").map(str::trim).unwrap_or_default().to_owned(),
        kind: kind.to_owned(),
        required: element.attr("required").is_some(),
        max_length: element.attr("maxlength").and_then(max_length),
    })
}

/// `FORM_NAME` in `packages/core/src/enquiry.ts`.
fn is_form_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Reads `maxlength` the way forms.ts does with `Number()`: blank is 0, and anything that
/// isn't a whole number is ignored. A negative or huge length doesn't fit, so it's ignored too.
fn max_length(value: &str) -> Option<u32> {
    let value = value.trim();
    if value.is_empty() {
        return Some(0);
    }
    let number = match value.get(..2).map(str::to_ascii_lowercase).as_deref() {
        Some("0x") => u32::from_str_radix(&value[2..], 16).ok()?.into(),
        Some("0o") => u32::from_str_radix(&value[2..], 8).ok()?.into(),
        Some("0b") => u32::from_str_radix(&value[2..], 2).ok()?.into(),
        _ => value.parse::<f64>().ok().filter(|number| number.is_finite())?,
    };

    (number.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&number)).then_some(number as u32)
}
