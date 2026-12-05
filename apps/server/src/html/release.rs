use std::cell::{Cell, RefCell};
use std::rc::Rc;

use lol_html::html_content::ContentType;
use lol_html::{RewriteStrSettings, doc_comments, doctype, element, end_tag};
use sha2::{Digest, Sha256};

use super::allowlist::PLATFORM_TAGS;
use super::check::{CheckedPage, check_page, has_errors};
use super::document::Document;
use super::ids::assign_element_ids;
use super::node::NodePipeline;
use super::outline::PageOutline;
use super::problem::{Problem, ProblemKind};
use super::rewrite;

/// The field name the honeypot input takes, so a page can't use it (`packages/core`).
pub const HONEYPOT_FIELD: &str = "website";

const HASH_LENGTH: usize = 16;

pub struct ReleaseOptions<'a> {
    pub theme_css: &'a str,
    /// `https://<primary host><path>`, or `None` when the site has no primary domain.
    pub canonical_url: Option<&'a str>,
    /// The Turnstile site key, required when the page has a `<site-form>`.
    pub sitekey: Option<&'a str>,
    /// Where the page loads the shared elements script from, e.g. `/_elements/<hash>.js`.
    pub elements_url: &'a str,
    /// Where the page loads its CSS from, given the CSS hash.
    pub css_url: &'a (dyn Fn(&str) -> String + Sync),
}

/// The finished page publish writes to the edge, from `buildRelease` in `packages/html`.
#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub draft_with_ids: String,
    pub html: String,
    pub hash: String,
    pub css: String,
    pub css_hash: String,
    pub outline: PageOutline,
    /// Whether the page loads the shared elements script.
    pub uses_elements: bool,
    pub warnings: Vec<Problem>,
}

/// The first 16 hex characters of the SHA-256 of `content`, like `hashContent` in `packages/core`.
pub fn hash_content(content: &str) -> String {
    let mut hash = hex::encode(Sha256::digest(content.as_bytes()));
    hash.truncate(HASH_LENGTH);
    hash
}

/// Turns a draft into the page publish serves, or every problem that stops it. Elements without
/// an id get a random one, so the same draft only gives the same hash once `draft_with_ids` has
/// been saved back.
pub async fn build_release(
    draft: &str,
    options: &ReleaseOptions<'_>,
    node: &impl NodePipeline,
) -> laravel::Result<Result<Release, Vec<Problem>>> {
    let draft_with_ids = assign_element_ids(draft)?;
    let checked = check_page(&draft_with_ids, options.theme_css, node).await?;
    let forms = form_problems(&draft_with_ids, options.sitekey);
    let CheckedPage { outline, warnings } = match checked {
        Ok(checked) if forms.is_empty() => checked,
        Ok(checked) => return Ok(Err(sorted([forms, checked.warnings].concat()))),
        Err(problems) => return Ok(Err(sorted([problems, forms].concat()))),
    };
    debug_assert!(!has_errors(&warnings));

    let Body {
        html: body,
        classes,
        uses_elements,
    } = rewrite_body(&draft_with_ids, options.sitekey)?;
    let css = node.compile_css(options.theme_css, &classes).await?;
    let css_hash = hash_content(&css);
    let html = format!(
        "<!doctype html>\n{}",
        add_to_head(&body, &head_tags(options, &css_hash, uses_elements))?.trim_start()
    );

    Ok(Ok(Release {
        draft_with_ids,
        hash: hash_content(&html),
        html,
        css,
        css_hash,
        outline,
        uses_elements,
        warnings,
    }))
}

fn sorted(mut problems: Vec<Problem>) -> Vec<Problem> {
    problems.sort_by_key(|problem| problem.line);
    problems
}

/// Forms need a Turnstile site key to publish, and can't use the honeypot's field name.
fn form_problems(html: &str, sitekey: Option<&str>) -> Vec<Problem> {
    let document = Document::parse(html);
    let mut problems = Vec::new();
    for form in document.html.root_element().descendent_elements() {
        if form.value().name() != "site-form" {
            continue;
        }
        if sitekey.is_none() {
            problems.push(Problem {
                line: document.line(form),
                kind: ProblemKind::Sitekey,
            });
        }
        for field in form.descendent_elements().skip(1) {
            if field.attr("name") == Some(HONEYPOT_FIELD) {
                problems.push(Problem {
                    line: document.line(field),
                    kind: ProblemKind::Honeypot,
                });
            }
        }
    }
    problems
}

struct Body {
    html: String,
    /// The page's class tokens in order, the honeypot's included, for the CSS compile.
    classes: Vec<String>,
    uses_elements: bool,
}

/// Drops the doctype and comments, and gives each form its site key and honeypot.
fn rewrite_body(html: &str, sitekey: Option<&str>) -> laravel::Result<Body> {
    let classes = RefCell::new(Vec::<String>::new());
    let uses_elements = Cell::new(false);
    let add_classes = |class: &str| {
        let mut classes = classes.borrow_mut();
        for token in class.split_whitespace() {
            if !classes.iter().any(|existing| existing == token) {
                classes.push(token.to_owned());
            }
        }
    };

    let honeypot = format!(
        r#"<input name="{HONEYPOT_FIELD}" class="sr-only" tabindex="-1" autocomplete="off" aria-hidden="true">"#
    );
    let html = rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("*", |el| {
                if PLATFORM_TAGS.contains(&el.tag_name().as_str()) {
                    uses_elements.set(true);
                }
                add_classes(&el.get_attribute("class").unwrap_or_default());
                Ok(())
            }))
            .append_element_content_handler(element!("site-form", |el| {
                if let Some(sitekey) = sitekey {
                    el.set_attribute("sitekey", sitekey)?;
                }
                Ok(())
            }))
            .append_element_content_handler(element!("site-form form", |el| {
                if sitekey.is_some() {
                    el.prepend(&honeypot, ContentType::Html);
                    add_classes("sr-only");
                }
                Ok(())
            }))
            .append_document_content_handler(doctype!(|doctype| {
                doctype.remove();
                Ok(())
            }))
            .append_document_content_handler(doc_comments!(|comment| {
                comment.remove();
                Ok(())
            })),
    )?;

    Ok(Body {
        html,
        classes: classes.into_inner(),
        uses_elements: uses_elements.get(),
    })
}

/// The canonical link, the CSS link and, when needed, the elements script.
fn head_tags(options: &ReleaseOptions, css_hash: &str, uses_elements: bool) -> String {
    let mut tags = String::new();
    if let Some(url) = options.canonical_url {
        tags += &format!(r#"<link rel="canonical" href="{}">"#, escape(url));
    }
    tags += &format!(
        r#"<link rel="stylesheet" href="{}">"#,
        escape(&(options.css_url)(css_hash))
    );
    if uses_elements {
        tags += &format!(
            r#"<script type="module" src="{}"></script>"#,
            escape(options.elements_url)
        );
    }
    tags
}

/// Appends `tags` to the first `<head>`. Without a `</head>`, the head ends where `<body>` starts,
/// as `htmlparser2` reads it.
fn add_to_head(html: &str, tags: &str) -> laravel::Result<String> {
    let opened = Cell::new(false);
    let added = Rc::new(Cell::new(false));
    let tags = Rc::new(tags.to_owned());

    rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("head", |el| {
                if opened.replace(true) {
                    return Ok(());
                }
                let added = added.clone();
                let tags = tags.clone();
                el.on_end_tag(end_tag!(move |end| {
                    if !added.replace(true) {
                        end.before(&tags, ContentType::Html);
                    }
                    Ok(())
                }))
            }))
            .append_element_content_handler(element!("body", |el| {
                if opened.get() && !added.replace(true) {
                    el.before(&tags, ContentType::Html);
                }
                Ok(())
            })),
    )
}

/// Escapes an attribute value the way `dom-serializer` does.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\u{a0}', "&nbsp;")
}
