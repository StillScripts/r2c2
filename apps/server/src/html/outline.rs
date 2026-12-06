use std::sync::LazyLock;

use scraper::{ElementRef, Selector};
use serde::{Deserialize, Serialize};

use super::allowlist::HONEYPOT_FIELD;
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
pub(super) static SITE_FORM: LazyLock<Selector> = LazyLock::new(|| selector("site-form"));

const IGNORED_INPUTS: [&str; 5] = ["submit", "reset", "button", "image", "hidden"];

fn selector(css: &str) -> Selector {
    Selector::parse(css).expect("a valid selector")
}

impl PageOutline {
    /// Reads the outline out of `html`, or returns every problem found, in line order.
    ///
    /// Forms follow `packages/html/src/forms.ts`, so both pipelines agree on what a page declares.
    pub fn parse(html: &str) -> Result<Self, Vec<Problem>> {
        let mut problems = Vec::new();
        let outline = Self::read(&Document::parse(html), &mut problems);
        if problems.is_empty() {
            Ok(outline)
        } else {
            Problem::sort(&mut problems);
            Err(problems)
        }
    }

    /// The outline of `document`, adding what's wrong with it to `problems`.
    pub(super) fn read(document: &Document, problems: &mut Vec<Problem>) -> Self {
        let titles: Vec<String> = document
            .html
            .select(&TITLE)
            .map(|title| title.text().collect::<String>().trim().to_owned())
            .collect();
        let title = match titles.as_slice() {
            [title] if !title.is_empty() => title.clone(),
            _ => {
                problems.push(Problem {
                    line: 1,
                    kind: ProblemKind::PageTitle,
                });
                String::new()
            }
        };

        let descriptions: Vec<ElementRef> = document.html.select(&DESCRIPTION).collect();
        let description = match descriptions.as_slice() {
            [] => None,
            [meta] if !content(meta).is_empty() => Some(content(meta).to_owned()),
            [meta] | [_, meta, ..] => {
                problems.push(Problem {
                    line: document.line(*meta),
                    kind: ProblemKind::PageDescription,
                });
                None
            }
        };

        Self {
            title,
            description,
            forms: forms_in(document, problems),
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
        for element in form.descendent_elements().skip(1) {
            // Publish adds a field by this name to catch bots.
            if element.attr("name") == Some(HONEYPOT_FIELD) {
                problem(element, ProblemKind::Honeypot);
            }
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

fn content<'a>(meta: &ElementRef<'a>) -> &'a str {
    meta.attr("content").unwrap_or_default().trim()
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

/// `FORM_NAME` in `packages/core/src/enquiry.ts`, for a name already known not to be empty.
pub(crate) fn is_form_name(name: &str) -> bool {
    name.bytes()
        .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

/// Reads `maxlength` the way forms.ts does with `Number()`: blank is 0, and anything that
/// isn't a whole number is ignored. A negative or huge length doesn't fit, so it's ignored too.
fn max_length(value: &str) -> Option<u32> {
    let value = value.trim();
    if value.is_empty() {
        return Some(0);
    }
    let radix = match value.as_bytes() {
        [b'0', b'x' | b'X', ..] => 16,
        [b'0', b'o' | b'O', ..] => 8,
        [b'0', b'b' | b'B', ..] => 2,
        _ => {
            let number: f64 = value.parse().ok()?;
            return (number.fract() == 0.0 && (0.0..=f64::from(u32::MAX)).contains(&number)).then_some(number as u32);
        }
    };
    // `from_str_radix` takes a sign, but `Number("0x+10")` is NaN.
    let digits = &value[2..];
    if digits.starts_with('+') {
        return None;
    }
    u32::from_str_radix(digits, radix).ok()
}
