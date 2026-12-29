use std::fmt;

use super::allowlist::{ASSETS_PREFIX, HONEYPOT_FIELD, MAX_PAGE_BYTES, MAX_PART_BYTES};

/// Something wrong with a page's HTML, at the line where it starts.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    /// The shared part the line is in, or `None` for the page's own HTML.
    pub part: Option<String>,
    pub line: u64,
    pub kind: ProblemKind,
}

impl Problem {
    pub fn new(line: u64, kind: ProblemKind) -> Self {
        Self { part: None, line, kind }
    }

    /// The page's problems in line order, then each part's, keeping the order problems were found
    /// in within a line.
    pub fn sort(problems: &mut [Problem]) {
        problems.sort_by(|a, b| (&a.part, a.line).cmp(&(&b.part, b.line)));
    }

    /// Writes each error among `problems` on its own indented line, leaving out warnings.
    pub fn write_errors(f: &mut fmt::Formatter<'_>, problems: &[Problem]) -> fmt::Result {
        problems
            .iter()
            .filter(|problem| problem.kind.severity() == Severity::Error)
            .try_for_each(|problem| write!(f, "\n  {problem}"))
    }

    /// The errors, then the warnings.
    pub fn by_severity(problems: Vec<Problem>) -> (Vec<Problem>, Vec<Problem>) {
        problems
            .into_iter()
            .partition(|problem| problem.kind.severity() == Severity::Error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    /// Blocks the save or publish.
    Error,
    /// Reported, but doesn't block.
    Warning,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ProblemKind {
    PageSize,
    PageHead,
    PageTitle,
    PageDescription,
    FormWithoutName,
    FormName,
    DuplicateForm {
        form: String,
    },
    FieldWithoutName,
    DuplicateField {
        field: String,
    },
    Tag {
        tag: String,
    },
    InlineHandler {
        attribute: String,
    },
    CssSyntax {
        message: String,
    },
    /// An at-rule that loads other CSS, or that only Tailwind understands.
    CssAtRule {
        name: String,
    },
    CssUrl {
        url: String,
    },
    /// A function only Tailwind understands.
    CssFunction {
        name: String,
    },
    Attribute {
        attribute: String,
        tag: String,
    },
    MetaName,
    Scheme {
        scheme: String,
    },
    FormAction,
    SiteMedia {
        url: String,
    },
    /// An `/assets/` image the site's media library doesn't hold, found when publishing.
    UnknownMedia {
        url: String,
    },
    ImageAlt,
    LinkText,
    ClassUrl {
        class: String,
    },
    /// From the html-validate rules `packages/html` runs in the pipeline Worker (ADR-039).
    Structure {
        rule: String,
        message: String,
    },
    /// Markup a streaming parser can't read one way only, such as a `<title>` in a `<select>`,
    /// so `lol_html` can't rewrite it safely.
    AmbiguousMarkup,
    /// Defence in depth: the allowlist sanitiser would have changed a page the house rules passed.
    Sanitiser,
    Sitekey,
    Honeypot,
    PreferComponents {
        count: usize,
        components: Vec<String>,
    },
    UnknownClass {
        class: String,
    },
    /// A `<site-part>` without a usable name.
    PartName,
    UnknownPart {
        part: String,
        parts: Vec<String>,
    },
    DuplicatePart {
        part: String,
    },
    PartNotEmpty,
    PartPlace,
    /// An `id` used both in a part and elsewhere on the page it's filled into.
    SharedId {
        id: String,
    },
    PartSize,
    /// A tag of the page around a part, or another part, inside one.
    PartTag {
        tag: String,
    },
    UnclosedTag {
        tag: String,
    },
    StrayTag {
        tag: String,
    },
    /// Something in a part swallows whatever comes after it.
    OpenPart,
}

impl ProblemKind {
    /// The rule id `packages/html` reports the same problem under.
    pub fn rule(&self) -> &str {
        match self {
            Self::PageSize => "page-size",
            Self::PageHead => "page-head",
            Self::PageTitle => "page-title",
            Self::PageDescription => "page-description",
            Self::FormWithoutName
            | Self::FormName
            | Self::DuplicateForm { .. }
            | Self::FieldWithoutName
            | Self::DuplicateField { .. } => "site-form",
            Self::Tag { .. } => "allowed-tags",
            Self::InlineHandler { .. } => "no-inline-handlers",
            Self::CssSyntax { .. } => "css-syntax",
            Self::CssAtRule { .. } => "css-at-rule",
            Self::CssUrl { .. } => "css-url",
            Self::CssFunction { .. } => "css-function",
            Self::Attribute { .. } => "allowed-attributes",
            Self::MetaName => "allowed-meta",
            Self::Scheme { .. } | Self::FormAction => "allowed-urls",
            Self::SiteMedia { .. } | Self::UnknownMedia { .. } => "site-media",
            Self::ImageAlt => "img-alt",
            Self::LinkText => "link-text",
            Self::ClassUrl { .. } => "no-url",
            Self::Structure { rule, .. } => rule,
            Self::AmbiguousMarkup => "ambiguous-markup",
            Self::Sanitiser => "sanitiser",
            Self::Sitekey => "sitekey",
            Self::Honeypot => "honeypot",
            Self::PreferComponents { .. } => "prefer-components",
            Self::UnknownClass { .. } => "unknown-class",
            Self::PartName
            | Self::UnknownPart { .. }
            | Self::DuplicatePart { .. }
            | Self::PartNotEmpty
            | Self::PartPlace
            | Self::SharedId { .. }
            | Self::PartSize
            | Self::PartTag { .. }
            | Self::UnclosedTag { .. }
            | Self::StrayTag { .. }
            | Self::OpenPart => "site-part",
        }
    }

    pub fn severity(&self) -> Severity {
        match self {
            Self::PreferComponents { .. } | Self::UnknownClass { .. } => Severity::Warning,
            _ => Severity::Error,
        }
    }
}

impl fmt::Display for ProblemKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::PageSize => write!(f, "The page is over {} KB.", MAX_PAGE_BYTES / 1024),
            Self::PageHead => f.write_str("The page needs a <head> for its <title> and description."),
            Self::PageTitle => f.write_str("The page needs one non-empty <title>."),
            Self::PageDescription => {
                f.write_str(r#"The page can have one <meta name="description">, and it needs content."#)
            }
            Self::FormWithoutName => f.write_str("<site-form> needs a name attribute."),
            Self::FormName => {
                f.write_str(r#"Form names use lowercase letters, numbers and hyphens, like "contact-us"."#)
            }
            Self::DuplicateForm { form } => write!(f, r#"There's already a form named "{form}" on this page."#),
            Self::FieldWithoutName => f.write_str("Fields in a form need a name attribute."),
            Self::DuplicateField { field } => write!(f, r#"The form already has a field named "{field}"."#),
            Self::Tag { tag } => write!(f, "<{tag}> isn't allowed."),
            Self::InlineHandler { attribute } => write!(f, "Inline handlers like {attribute} aren't allowed."),
            Self::CssSyntax { message } => write!(f, "This isn't valid CSS: {message}."),
            Self::CssAtRule { name } if ["import", "namespace"].contains(&name.as_str()) => {
                write!(f, "@{name} isn't allowed. Put the CSS itself in the page.")
            }
            Self::CssAtRule { name } => write!(
                f,
                "@{name} isn't a CSS rule a page can use. Tailwind's own rules go in the site's theme, with update_theme."
            ),
            Self::CssUrl { url } => write!(
                f,
                "{url} isn't site media. CSS can only load the site's images, by their {ASSETS_PREFIX} path."
            ),
            Self::CssFunction { name } => write!(
                f,
                "{name}() only works in Tailwind. Use the theme's variables, like var(--color-brand)."
            ),
            Self::Attribute { attribute, tag } => write!(f, "{attribute} isn't allowed on <{tag}>."),
            Self::MetaName => f.write_str("Only description and viewport meta tags are allowed."),
            Self::Scheme { scheme } => write!(f, "{scheme}: URLs aren't allowed."),
            Self::FormAction => f.write_str("Forms can only post to this site."),
            Self::SiteMedia { url } => write!(
                f,
                "{url} isn't site media. Upload it and use its {} path.",
                ASSETS_PREFIX
            ),
            Self::UnknownMedia { url } => write!(
                f,
                "{url} isn't in the site's media library. list_media gives the images it holds."
            ),
            Self::ImageAlt => f.write_str("Images need alt text describing them."),
            Self::LinkText => f.write_str("Link text should say where the link goes."),
            Self::ClassUrl { class } => write!(f, "{class} isn't allowed. Images come from the site's media."),
            Self::Structure { message, .. } => f.write_str(message),
            Self::AmbiguousMarkup => f.write_str(
                "Part of the page can be read two ways, like a <title> inside a <select>. Fix the nesting so the page can be published.",
            ),
            Self::Sanitiser => f.write_str("The sanitiser changed a page that passed the house rules."),
            Self::Sitekey => f.write_str("Forms can't be published yet: the site has no Turnstile site key."),
            Self::Honeypot => write!(f, r#""{HONEYPOT_FIELD}" is reserved; give this field another name."#),
            Self::PreferComponents { count, components } if components.is_empty() => write!(
                f,
                "{count} utility classes. Consider adding a component class for this to the site's theme."
            ),
            Self::PreferComponents { count, components } => write!(
                f,
                "{count} utility classes. Consider a component class like {}.",
                components.join(", ")
            ),
            Self::UnknownClass { class } => {
                write!(
                    f,
                    "{class} doesn't match anything in this site's theme, so it has no effect."
                )
            }
            Self::PartName => f.write_str(
                r#"<site-part> needs the name of a part, in lowercase letters, numbers and hyphens, like "header"."#,
            ),
            Self::UnknownPart { part, parts } if parts.is_empty() => write!(
                f,
                r#"The site has no part named "{part}". Make it with save_part first."#
            ),
            Self::UnknownPart { part, parts } => {
                write!(f, r#"The site has no part named "{part}". It has: {}."#, parts.join(", "))
            }
            Self::DuplicatePart { part } => {
                write!(f, r#"The page already uses the part "{part}". A page can use each part once."#)
            }
            Self::PartNotEmpty => f.write_str(
                r#"<site-part> has to be empty and closed, like <site-part name="header"></site-part>."#,
            ),
            Self::PartPlace => f.write_str(
                "<site-part> goes directly inside <body>, <header>, <footer>, <main>, <nav>, <section>, <article>, <aside> or <div>.",
            ),
            Self::SharedId { id } => write!(
                f,
                r#"The id "{id}" is already used elsewhere on the page. An id has to be unique across the page and its parts."#
            ),
            Self::PartSize => write!(f, "The part is over {} KB.", MAX_PART_BYTES / 1024),
            Self::PartTag { tag } => write!(
                f,
                "<{tag}> doesn't belong in a part, which holds HTML for the page's <body> and no other parts."
            ),
            Self::UnclosedTag { tag } => write!(f, "<{tag}> is never closed. In a part, every tag needs its closing tag."),
            Self::StrayTag { tag } => write!(f, "</{tag}> closes nothing in this part."),
            Self::OpenPart => f.write_str("A comment, a tag, a <style> or a <textarea> is left open."),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.part {
            Some(part) => write!(f, r#"In the part "{part}", line {}: {}"#, self.line, self.kind),
            None => write!(f, "Line {}: {}", self.line, self.kind),
        }
    }
}
