use std::cell::{Cell, RefCell};
use std::collections::HashSet;
use std::rc::Rc;
use std::sync::LazyLock;

use lol_html::html_content::ContentType;
use lol_html::{RewriteStrSettings, doc_comments, doctype, element, end_tag, text};
use scraper::Selector;
use sha2::{Digest, Sha256};

use super::allowlist::HONEYPOT_FIELD;
use super::allowlist::STYLE_TAG;
use super::check::{CheckedDraft, check_filled};
use super::css::{decode_attribute, inline_rule, read_style_attribute, read_style_block};
use super::document::Document;
use super::media::media_urls;
use super::outline::{PageOutline, SITE_FORM};
use super::parts::Parts;
use super::pipeline::Pipeline;
use super::problem::{Problem, ProblemKind};
use super::{rewrite, rewrite_failed};

const HASH_LENGTH: usize = 16;

static OWN_CSS: LazyLock<Selector> = LazyLock::new(|| Selector::parse("style, [style]").expect("a valid selector"));

pub struct ReleaseOptions<'a> {
    pub theme_css: &'a str,
    /// What the page's `<site-part>` tags are filled in with.
    pub parts: &'a Parts,
    /// The URLs of the images the site holds: any other `/assets/` image stops the publish.
    /// `None` skips the check.
    pub held_media: Option<&'a HashSet<String>>,
    /// Where the page is served, for marking the current page's link in its parts.
    pub path: &'a str,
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
    hash_bytes(content.as_bytes())
}

/// The first 16 hex digits of `bytes`' SHA-256, as [`hash_content`] gives for text.
pub fn hash_bytes(bytes: &[u8]) -> String {
    let mut hash = hex::encode(Sha256::digest(bytes));
    hash.truncate(HASH_LENGTH);
    hash
}

/// Turns a draft into the page publish serves, or every problem that stops it. Elements without
/// an id get a random one, so the same draft only gives the same hash once `draft_with_ids` has
/// been saved back.
pub async fn build_release(
    draft: &str,
    options: &ReleaseOptions<'_>,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<Release, Vec<Problem>>> {
    let filled = match options.parts.fill(draft)? {
        Ok(filled) => filled,
        Err(problems) => return Ok(Err(problems)),
    };
    let missing = missing_media(&filled.html, options.held_media);
    if !missing.is_empty() {
        return Ok(Err(filled.locate(missing)));
    }
    let checked = check_filled(draft, &filled, options.theme_css, pipeline).await?;
    let mut sitekey = filled.locate(sitekey_problems(&filled.html, options.sitekey));
    let CheckedDraft {
        draft_with_ids,
        outline,
        warnings,
    } = match checked {
        Ok(checked) if sitekey.is_empty() => checked,
        Ok(CheckedDraft { mut warnings, .. }) | Err(mut warnings) => {
            sitekey.append(&mut warnings);
            Problem::sort(&mut sitekey);
            return Ok(Err(sitekey));
        }
    };

    let Body {
        html: body,
        classes,
        css: page_css,
        uses_elements,
    } = rewrite_body(&options.parts.render(&draft_with_ids, options.path)?, options.sitekey)?;
    let css = pipeline.compile_css(options.theme_css, &classes, &page_css).await?;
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

/// The page's `/assets/` images that aren't in `held`, so a mistyped hash can't go live as a
/// broken image (ADR-043).
fn missing_media(html: &str, held: Option<&HashSet<String>>) -> Vec<Problem> {
    let Some(held) = held else { return vec![] };
    media_urls(html)
        .into_iter()
        .filter(|(_, url)| !held.contains(url))
        .map(|(line, url)| Problem::new(line, ProblemKind::UnknownMedia { url }))
        .collect()
}

/// Forms need a Turnstile site key to publish.
fn sitekey_problems(html: &str, sitekey: Option<&str>) -> Vec<Problem> {
    if sitekey.is_some() || !html.contains("<site-form") {
        return vec![];
    }
    let document = Document::parse(html);
    document
        .html
        .select(&SITE_FORM)
        .map(|form| Problem::new(document.line(form), ProblemKind::Sitekey))
        .collect()
}

struct Body {
    html: String,
    /// The page's class tokens in order, the honeypot's included, for the CSS compile.
    classes: Vec<String>,
    /// The page's own CSS: its `<style>` blocks in order, then a rule for each `style` attribute.
    css: String,
    uses_elements: bool,
}

/// Drops the doctype and comments, gives each form its site key and honeypot, and takes out the
/// page's own CSS, which the page policy would block (ADR-048).
fn rewrite_body(html: &str, sitekey: Option<&str>) -> laravel::Result<Body> {
    let classes = RefCell::new((Vec::<String>::new(), HashSet::<String>::new()));
    let uses_elements = Cell::new(false);
    let add_classes = |class: &str| {
        let (classes, seen) = &mut *classes.borrow_mut();
        for token in class.split_whitespace() {
            if seen.insert(token.to_owned()) {
                classes.push(token.to_owned());
            }
        }
    };

    let style_blocks = RefCell::new(Vec::<String>::new());
    let inline_rules = RefCell::new(Vec::<String>::new());

    let honeypot = format!(
        r#"<input name="{HONEYPOT_FIELD}" class="sr-only" tabindex="-1" autocomplete="off" aria-hidden="true">"#
    );
    let html = rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("*", |el| {
                add_classes(&decode_attribute(&el.get_attribute("class").unwrap_or_default()));
                Ok(())
            }))
            .append_element_content_handler(element!(STYLE_TAG, |el| {
                style_blocks.borrow_mut().push(String::new());
                el.remove();
                Ok(())
            }))
            .append_element_content_handler(text!(STYLE_TAG, |text| {
                if let Some(block) = style_blocks.borrow_mut().last_mut() {
                    *block += text.as_str();
                }
                Ok(())
            }))
            .append_element_content_handler(element!("[style]", |el| {
                let style = decode_attribute(&el.get_attribute("style").unwrap_or_default());
                el.remove_attribute("style");
                let declarations = read_style_attribute(&style).css;
                if declarations.is_empty() {
                    return Ok(());
                }
                let (class, rule) = inline_rule(&declarations);
                let classes = el.get_attribute("class").unwrap_or_default();
                el.set_attribute("class", format!("{classes} {class}").trim_start())?;
                let mut rules = inline_rules.borrow_mut();
                if !rules.contains(&rule) {
                    rules.push(rule);
                }
                Ok(())
            }))
            .append_element_content_handler(element!("site-form", |el| {
                uses_elements.set(true);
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
    )
    .map_err(rewrite_failed)?;
    if Document::parse(&html).html.select(&OWN_CSS).next().is_some() {
        return Err(laravel::Error::msg("a page's own CSS was left in its HTML"));
    }

    let mut css: Vec<String> = style_blocks
        .into_inner()
        .iter()
        .map(|block| read_style_block(block).css)
        .collect();
    css.extend(inline_rules.into_inner());

    Ok(Body {
        html,
        classes: classes.into_inner().0,
        css: css.join("\n"),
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

    rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("head", |el| {
                if opened.replace(true) {
                    return Ok(());
                }
                let added = added.clone();
                let tags = tags.to_owned();
                el.on_end_tag(end_tag!(move |end| {
                    if !added.replace(true) {
                        end.before(&tags, ContentType::Html);
                    }
                    Ok(())
                }))
            }))
            .append_element_content_handler(element!("body", |el| {
                if opened.get() && !added.replace(true) {
                    el.before(tags, ContentType::Html);
                }
                Ok(())
            })),
    )
    .map_err(rewrite_failed)
}

/// Escapes an attribute value the way `dom-serializer` does.
fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\u{a0}', "&nbsp;")
}
