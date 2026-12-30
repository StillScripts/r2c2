//! The tags, attributes and URLs a page may use, from `packages/html/src/allowlist.ts`.

use super::ids::ID_ATTRIBUTE;
use super::problem::ProblemKind;

pub const ASSETS_PREFIX: &str = "/assets/";

pub const MAX_PAGE_BYTES: usize = 500 * 1024;
/// The largest theme a site can save (`MAX_THEME_BYTES` in `packages/html`).
pub const MAX_THEME_BYTES: usize = 100 * 1024;

/// The largest shared part a site can save.
pub const MAX_PART_BYTES: usize = 100 * 1024;

/// Placed in a page where a shared part goes. It isn't in `ALLOWED_TAGS`: the checks see the page
/// with its parts filled in.
pub const PART_TAG: &str = "site-part";
/// How a part's tag starts, for skipping HTML that has none without parsing it.
pub const PART_TAG_START: &str = "<site-part";

/// The field name the honeypot input takes, so a page can't use it (`packages/core`).
pub const HONEYPOT_FIELD: &str = "website";

/// Holds a page's own CSS. It takes no attributes, and publishing moves what's in it to the page's
/// stylesheet.
pub const STYLE_TAG: &str = "style";

pub const ALLOWED_TAGS: &[&str] = &[
    "html",
    "head",
    "body",
    "title",
    "meta",
    STYLE_TAG, //
    "header",
    "footer",
    "main",
    "nav",
    "section",
    "article",
    "aside", //
    "div",
    "span",
    "p",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "blockquote", //
    "a",
    "strong",
    "em",
    "b",
    "i",
    "small",
    "br",
    "hr",
    "time",
    "address",
    "code",
    "pre",
    "sub",
    "sup", //
    "ul",
    "ol",
    "li",
    "dl",
    "dt",
    "dd", //
    "table",
    "thead",
    "tbody",
    "tfoot",
    "tr",
    "th",
    "td",
    "caption", //
    "details",
    "summary", //
    "figure",
    "figcaption",
    "img",
    "picture",
    "source", //
    "form",
    "label",
    "input",
    "textarea",
    "select",
    "option",
    "button", //
    "site-form",
];

pub const GLOBAL_ATTRIBUTES: &[&str] = &["class", "style", "id", ID_ATTRIBUTE, "role", "lang", "dir", "title"];

pub const GLOBAL_ATTRIBUTE_PREFIX: &str = "aria-";

pub const TAG_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("html", &["lang"]),
    ("meta", &["charset", "name", "content"]),
    ("a", &["href", "target", "rel"]),
    ("img", &["src", "srcset", "sizes", "alt", "width", "height", "loading"]),
    ("source", &["srcset", "sizes", "type", "media"]),
    ("time", &["datetime"]),
    ("details", &["open", "name"]),
    ("th", &["scope", "colspan", "rowspan"]),
    ("td", &["colspan", "rowspan"]),
    ("form", &["method", "action"]),
    ("label", &["for"]),
    (
        "input",
        &[
            "name",
            "type",
            "value",
            "placeholder",
            "required",
            "maxlength",
            "minlength",
            "min",
            "max",
            "step",
            "pattern",
            "autocomplete",
        ],
    ),
    ("textarea", &["name", "placeholder", "required", "maxlength", "rows"]),
    ("select", &["name", "required"]),
    ("option", &["value", "selected"]),
    ("button", &["type"]),
    ("site-form", &["name"]),
];

pub const ALLOWED_SCHEMES: &[&str] = &["http", "https", "mailto", "tel"];
const URL_ATTRIBUTES: &[&str] = &["href", "src", "srcset", "action"];
const REQUEST_ATTRIBUTES: &[&str] = &["src", "srcset"];
const META_NAMES: &[&str] = &["description", "viewport"];

pub fn tag_attributes(tag: &str) -> &'static [&'static str] {
    TAG_ATTRIBUTES
        .iter()
        .find(|(name, _)| *name == tag)
        .map_or(&[], |(_, attributes)| attributes)
}

fn is_allowed_attribute(tag: &str, name: &str) -> bool {
    GLOBAL_ATTRIBUTES.contains(&name)
        || name.starts_with(GLOBAL_ATTRIBUTE_PREFIX)
        || tag_attributes(tag).contains(&name)
}

/// A URL's scheme, lowercased and ignoring the whitespace and control characters browsers drop.
fn scheme(url: &str) -> Option<String> {
    let url: String = url
        .chars()
        .filter(|c| !(c.is_whitespace() || c.is_control() || *c == '\u{feff}'))
        .flat_map(char::to_lowercase)
        .collect();
    let (scheme, _) = url.split_once(':')?;
    let mut chars = scheme.chars();
    let valid = chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '+' | '.' | '-'));
    valid.then(|| scheme.to_owned())
}

fn url_problem(name: &str, url: &str) -> Option<ProblemKind> {
    let scheme = scheme(url);
    if let Some(scheme) = &scheme
        && !ALLOWED_SCHEMES.contains(&scheme.as_str())
    {
        return Some(ProblemKind::Scheme { scheme: scheme.clone() });
    }
    if REQUEST_ATTRIBUTES.contains(&name) && !url.starts_with(ASSETS_PREFIX) {
        return Some(ProblemKind::SiteMedia { url: url.to_owned() });
    }
    if name == "action" && (scheme.is_some() || url.starts_with("//")) {
        return Some(ProblemKind::FormAction);
    }
    None
}

/// Why `name="value"` isn't allowed on `<tag>`, if it isn't.
/// The URL of each candidate in a `srcset`; an empty candidate gives an empty URL.
pub fn srcset_urls(srcset: &str) -> impl Iterator<Item = &str> {
    srcset
        .split(',')
        .map(|candidate| candidate.split_whitespace().next().unwrap_or_default())
}

pub fn attribute_problem(tag: &str, name: &str, value: &str) -> Option<ProblemKind> {
    if name.starts_with("on") {
        return Some(ProblemKind::InlineHandler {
            attribute: name.to_owned(),
        });
    }
    if tag == STYLE_TAG || !is_allowed_attribute(tag, name) {
        return Some(ProblemKind::Attribute {
            attribute: name.to_owned(),
            tag: tag.to_owned(),
        });
    }
    if tag == "meta" && name == "name" && !META_NAMES.contains(&value) {
        return Some(ProblemKind::MetaName);
    }
    if !URL_ATTRIBUTES.contains(&name) {
        return None;
    }
    if name == "srcset" {
        srcset_urls(value).find_map(|url| url_problem(name, url))
    } else {
        url_problem(name, value)
    }
}
