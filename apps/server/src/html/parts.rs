use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::LazyLock;

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::states::RawKind;
use html5ever::tokenizer::{BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer};
use lol_html::errors::RewritingError;
use lol_html::{RewriteStrSettings, element, end_tag};
use scraper::{Element, ElementRef, Selector};

use super::allowlist::{MAX_PART_BYTES, PART_TAG, PART_TAG_START};
use super::check::{check_page, has_errors, page_problem};
use super::document::Document;
use super::ids::{ID_ATTRIBUTE, assign_element_ids};
use super::outline::is_form_name;
use super::pipeline::Pipeline;
use super::problem::{Problem, ProblemKind};
use super::{rewrite, rewrite_failed};

/// Elements that hold any block HTML, so a part can go directly inside one.
const PART_PARENTS: [&str; 9] = [
    "body", "header", "footer", "main", "nav", "section", "article", "aside", "div",
];

/// Tags of the page around a part.
const PAGE_TAGS: [&str; 5] = ["html", "head", "body", "title", "meta"];

const VOID_TAGS: [&str; 13] = [
    "area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr",
];

static SITE_PART: LazyLock<Selector> = LazyLock::new(|| Selector::parse(PART_TAG).expect("a valid selector"));
static HAS_ID: LazyLock<Selector> = LazyLock::new(|| Selector::parse("[id]").expect("a valid selector"));

/// A part's name: lowercase letters, numbers and hyphens, like a form's.
pub fn is_part_name(name: &str) -> bool {
    !name.is_empty() && is_form_name(name)
}

/// The names of the parts a page uses, each once.
pub fn part_names(html: &str) -> laravel::Result<Vec<String>> {
    let tags = part_tags(html).map_err(rewrite_failed)?;
    Ok(super::unique(tags.iter().map(|tag| tag.name.as_str())))
}

/// The HTML of each of a site's parts by name, to fill its pages' `<site-part>` tags with.
#[derive(Clone, Debug, Default)]
pub struct Parts(BTreeMap<String, String>);

impl FromIterator<(String, String)> for Parts {
    fn from_iter<I: IntoIterator<Item = (String, String)>>(parts: I) -> Self {
        Self(parts.into_iter().collect())
    }
}

impl Parts {
    /// Adds the part called `name`, or replaces its HTML.
    pub fn insert(&mut self, name: &str, html: &str) {
        self.0.insert(name.to_owned(), html.to_owned());
    }

    /// `page` with each part's HTML as written in place of its tag, for checking, or what's wrong
    /// with the tags.
    pub fn fill(&self, page: &str) -> laravel::Result<Result<Filled, Vec<Problem>>> {
        let tags = match part_tags(page) {
            Ok(tags) => tags,
            Err(RewritingError::ParsingAmbiguity(_)) => {
                return Ok(Err(vec![page_problem(ProblemKind::AmbiguousMarkup)]));
            }
            Err(error) => return Err(rewrite_failed(error)),
        };
        let problems = self.tag_problems(page, &tags);
        if !problems.is_empty() {
            return Ok(Err(problems));
        }

        let filled = Filled::splice(page, &tags, |name| Ok(self.0[name].clone()))?;
        let shared = filled.shared_ids();
        Ok(if shared.is_empty() { Ok(filled) } else { Err(shared) })
    }

    /// A page `fill` accepts, filled in as it's served at `path`: each part's element ids start
    /// with its name, so they can't clash with the page's, and its links to `path` are marked as
    /// the current page.
    pub(super) fn render(&self, page: &str, path: &str) -> laravel::Result<String> {
        let tags = part_tags(page).map_err(rewrite_failed)?;
        Ok(Filled::splice(page, &tags, |name| rendered(name, &self.0[name], path))?.html)
    }

    fn tag_problems(&self, page: &str, tags: &[PartTag]) -> Vec<Problem> {
        if tags.is_empty() {
            return vec![];
        }
        let document = Document::parse(page);
        let mut parents = document.html.select(&SITE_PART).map(parent_tag);
        let mut problems = Vec::new();
        let mut seen = HashSet::new();

        for tag in tags {
            let line = 1 + newlines(&page[..tag.range.start]);
            let mut problem = |kind| problems.push(Problem::new(line, kind));
            let parent = parents.next().flatten();
            if tag.in_head || parent.is_none_or(|parent| !PART_PARENTS.contains(&parent)) {
                problem(ProblemKind::PartPlace);
            }
            if !tag.empty {
                problem(ProblemKind::PartNotEmpty);
            }
            for attribute in &tag.extra_attributes {
                problem(ProblemKind::Attribute {
                    attribute: attribute.clone(),
                    tag: PART_TAG.to_owned(),
                });
            }
            if !is_part_name(&tag.name) {
                problem(ProblemKind::PartName);
            } else if !self.0.contains_key(&tag.name) {
                problem(ProblemKind::UnknownPart {
                    part: tag.name.clone(),
                    parts: self.0.keys().cloned().collect(),
                });
            } else if !seen.insert(&tag.name) {
                problem(ProblemKind::DuplicatePart { part: tag.name.clone() });
            }
        }
        problems
    }
}

fn parent_tag(element: ElementRef<'_>) -> Option<&str> {
    element.parent_element().map(|parent| parent.value().name())
}

fn rendered(name: &str, html: &str, path: &str) -> laravel::Result<String> {
    rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("*", |el| {
                if let Some(id) = el.get_attribute(ID_ATTRIBUTE) {
                    el.set_attribute(ID_ATTRIBUTE, &format!("{name}-{id}"))?;
                }
                Ok(())
            }))
            .append_element_content_handler(element!("a[href]", |el| {
                if el.get_attribute("href").as_deref() == Some(path) && !el.has_attribute("aria-current") {
                    el.set_attribute("aria-current", "page")?;
                }
                Ok(())
            })),
    )
    .map_err(rewrite_failed)
}

/// A `<site-part>` as written in a page.
struct PartTag {
    name: String,
    /// From the start of the tag to the end of its closing tag.
    range: Range<usize>,
    /// Whether it has a closing tag and nothing but space before it.
    empty: bool,
    in_head: bool,
    extra_attributes: Vec<String>,
}

fn part_tags(html: &str) -> Result<Vec<PartTag>, RewritingError> {
    if !html.to_ascii_lowercase().contains(PART_TAG_START) {
        return Ok(vec![]);
    }
    let in_head = Rc::new(Cell::new(false));
    let tags = RefCell::new(Vec::new());

    rewrite(
        html,
        RewriteStrSettings::new()
            .append_element_content_handler(element!("head", |el| {
                in_head.set(true);
                let in_head = in_head.clone();
                el.on_end_tag(end_tag!(move |_| {
                    in_head.set(false);
                    Ok(())
                }))
            }))
            .append_element_content_handler(element!("body", |_| {
                in_head.set(false);
                Ok(())
            }))
            .append_element_content_handler(element!(PART_TAG, |el| {
                let start = el.source_location().bytes();
                let end = closing_tag_end(html, start.end);
                tags.borrow_mut().push(PartTag {
                    name: el.get_attribute("name").unwrap_or_default().trim().to_owned(),
                    range: start.start..end.unwrap_or(start.end),
                    empty: end.is_some(),
                    in_head: in_head.get(),
                    extra_attributes: el
                        .attributes()
                        .iter()
                        .map(|attribute| attribute.name())
                        .filter(|name| !["name", ID_ATTRIBUTE].contains(&name.as_str()))
                        .collect(),
                });
                Ok(())
            })),
    )?;
    Ok(tags.into_inner())
}

/// Where the `</site-part>` that follows `from` ends, if only space comes before it.
fn closing_tag_end(html: &str, from: usize) -> Option<usize> {
    const CLOSING: &str = "</site-part";
    let rest = html[from..].trim_start();
    let after = rest
        .get(..CLOSING.len())
        .filter(|tag| tag.eq_ignore_ascii_case(CLOSING))
        .and_then(|_| rest[CLOSING.len()..].trim_start().strip_prefix('>'))?;
    Some(html.len() - after.len())
}

/// A page with its parts filled in, that remembers where each line came from.
#[derive(Debug)]
pub struct Filled {
    pub html: String,
    sections: Vec<Section>,
}

/// Lines of a filled page that come from one place.
#[derive(Debug)]
struct Section {
    /// Its first line in the filled page.
    line: u64,
    /// The part it comes from, or `None` for the page.
    part: Option<String>,
    /// Its first line there.
    source_line: u64,
}

impl Filled {
    /// Each part goes between line breaks of its own, so a line never holds two places' HTML.
    fn splice(page: &str, tags: &[PartTag], part: impl Fn(&str) -> laravel::Result<String>) -> laravel::Result<Self> {
        let mut html = String::with_capacity(page.len());
        let mut sections = vec![Section {
            line: 1,
            part: None,
            source_line: 1,
        }];
        let mut line = 1;
        let mut source_line = 1;
        let mut from = 0;

        for tag in tags {
            let before = &page[from..tag.range.start];
            let part = part(&tag.name)?;
            html += before;
            html.push('\n');
            html += &part;
            html.push('\n');

            line += newlines(before) + 1;
            sections.push(Section {
                line,
                part: Some(tag.name.clone()),
                source_line: 1,
            });
            line += newlines(&part) + 1;
            source_line += newlines(&page[from..tag.range.end]);
            sections.push(Section {
                line,
                part: None,
                source_line,
            });
            from = tag.range.end;
        }
        html += &page[from..];

        Ok(Self { html, sections })
    }

    fn section(&self, line: u64) -> &Section {
        let after = self.sections.partition_point(|section| section.line <= line);
        &self.sections[after.saturating_sub(1)]
    }

    /// `problems` found in the filled page, at the lines of the page or part they're really in.
    pub fn locate(&self, problems: Vec<Problem>) -> Vec<Problem> {
        let mut problems: Vec<Problem> = problems
            .into_iter()
            .map(|problem| {
                let section = self.section(problem.line);
                Problem {
                    line: problem.line - section.line + section.source_line,
                    part: section.part.clone(),
                    kind: problem.kind,
                }
            })
            .collect();
        Problem::sort(&mut problems);
        problems
    }

    /// Each `id` that a part shares with the page or another part, where it's used again.
    fn shared_ids(&self) -> Vec<Problem> {
        if self.sections.len() == 1 {
            return vec![];
        }
        let document = Document::parse(&self.html);
        let mut owners: HashMap<&str, &Option<String>> = HashMap::new();
        let mut problems = Vec::new();
        for element in document.html.select(&HAS_ID) {
            let (line, id) = (document.line(element), element.attr("id").unwrap_or_default());
            let part = &self.section(line).part;
            if *owners.entry(id).or_insert(part) != part {
                problems.push(Problem::new(line, ProblemKind::SharedId { id: id.to_owned() }));
            }
        }
        self.locate(problems)
    }
}

fn newlines(html: &str) -> u64 {
    html.bytes().filter(|byte| *byte == b'\n').count() as u64
}

/// A part that passed its checks, with its element ids assigned, ready to save.
#[derive(Debug)]
pub struct CheckedPart {
    pub html_with_ids: String,
    pub warnings: Vec<Problem>,
}

/// Saving a part: it has to be whole body HTML that passes the house rules on a page of its own.
/// Heading levels wait for the pages that use it, since a footer's `h2` is only right or wrong
/// there.
pub async fn check_part(
    html: &str,
    theme_css: &str,
    pipeline: &impl Pipeline,
) -> laravel::Result<Result<CheckedPart, Vec<Problem>>> {
    const NAME: &str = "part";
    const PAGE: &str = "<!doctype html><html lang=\"en\"><head><title>Part</title></head><body><site-part name=\"part\"></site-part></body></html>";

    if html.len() > MAX_PART_BYTES {
        return Ok(Err(vec![page_problem(ProblemKind::PartSize)]));
    }
    let problems = fragment_problems(html);
    if !problems.is_empty() {
        return Ok(Err(problems));
    }

    let parts = Parts::from_iter([(NAME.to_owned(), html.to_owned())]);
    let filled = match parts.fill(PAGE)? {
        Ok(filled) => filled,
        Err(problems) => return Ok(Err(problems)),
    };
    let problems = match check_page(&filled.html, theme_css, pipeline).await? {
        Ok(checked) => checked.warnings,
        Err(problems) => problems,
    };
    let problems: Vec<Problem> = filled
        .locate(problems)
        .into_iter()
        .filter(|problem| problem.kind.rule() != "heading-level")
        .map(|problem| Problem { part: None, ..problem })
        .collect();

    Ok(if has_errors(&problems) {
        Err(problems)
    } else {
        Ok(CheckedPart {
            html_with_ids: assign_element_ids(html)?,
            warnings: problems,
        })
    })
}

/// What stops `html` standing on its own: tags of the page around it, another part, or a tag or
/// comment left open or closed twice, which would swallow or cut short the page it's filled into.
/// The parser repairs all of these in its tree, so the tags are read as written.
fn fragment_problems(html: &str) -> Vec<Problem> {
    const END: &str = "r2c2-end";
    let tokenizer = Tokenizer::new(Tags::default(), Default::default());
    let input = BufferQueue::default();
    input.push_back(StrTendril::from(format!("{html}</{END}>")));
    let _ = tokenizer.feed(&input);
    tokenizer.end();

    let Tags { tags, .. } = tokenizer.sink;
    let mut tags = tags.into_inner();
    let mut problems = Vec::new();
    // A comment, attribute or textarea left open swallows the end marker.
    if tags.pop_if(|(_, name, _)| name == END).is_none() {
        problems.push(page_problem(ProblemKind::OpenPart));
        return problems;
    }

    let mut open: Vec<(u64, String)> = Vec::new();
    for (line, tag, kind) in tags {
        if kind == TagKind::StartTag {
            if PAGE_TAGS.contains(&tag.as_str()) || tag == PART_TAG {
                problems.push(Problem::new(line, ProblemKind::PartTag { tag: tag.clone() }));
            }
            if !VOID_TAGS.contains(&tag.as_str()) {
                open.push((line, tag));
            }
        } else if let Some(opened) = open.iter().rposition(|(_, name)| *name == tag) {
            problems.extend(open.split_off(opened).into_iter().skip(1).map(unclosed));
        } else {
            problems.push(Problem::new(line, ProblemKind::StrayTag { tag }));
        }
    }
    problems.extend(open.into_iter().map(unclosed));
    Problem::sort(&mut problems);
    problems
}

fn unclosed((line, tag): (u64, String)) -> Problem {
    Problem::new(line, ProblemKind::UnclosedTag { tag })
}

/// Collects a fragment's tags in order, each with its line.
#[derive(Default)]
struct Tags {
    tags: RefCell<Vec<(u64, String, TagKind)>>,
}

impl TokenSink for Tags {
    type Handle = ();

    fn process_token(&self, token: Token, line: u64) -> TokenSinkResult<()> {
        let Token::TagToken(tag) = token else {
            return TokenSinkResult::Continue;
        };
        let name = tag.name.to_string();
        let raw = match (tag.kind, name.as_str()) {
            (TagKind::StartTag, "textarea" | "title") => TokenSinkResult::RawData(RawKind::Rcdata),
            (TagKind::StartTag, "script" | "style") => TokenSinkResult::RawData(RawKind::Rawtext),
            _ => TokenSinkResult::Continue,
        };
        self.tags.borrow_mut().push((line, name, tag.kind));
        raw
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts() -> Parts {
        Parts::from_iter([
            (
                "header".to_owned(),
                "<header data-r2c2-id=\"a\">\n<a href=\"/\" data-r2c2-id=\"b\">Home</a>\n<a href=\"/about\">About</a></header>".to_owned(),
            ),
            ("footer".to_owned(), "<footer id=\"foot\">Us</footer>".to_owned()),
        ])
    }

    fn messages(problems: &[Problem]) -> Vec<String> {
        problems.iter().map(ToString::to_string).collect()
    }

    fn refused(page: &str) -> Vec<String> {
        messages(&parts().fill(page).expect("read").expect_err("refused"))
    }

    #[test]
    fn a_problem_is_reported_where_it_was_written() {
        let page = "<body>\n<p>1</p><SITE-PART name=\"header\">\n</SITE-PART ><p>2</p>\n<site-part name=footer></site-part>\n<p>3</p></body>";
        let filled = parts().fill(page).expect("read").expect("filled");

        for (index, text) in filled.html.lines().enumerate() {
            let located = filled.locate(vec![Problem::new(index as u64 + 1, ProblemKind::ImageAlt)]);
            let source = match located[0].part.as_deref() {
                Some(part) => &parts().0[part],
                None => page,
            };
            let line = source.lines().nth(located[0].line as usize - 1).expect("a line");
            assert!(line.contains(text), "{text:?} isn't on {line:?}");
        }
        assert!(!filled.html.to_lowercase().contains("site-part"));
    }

    #[test]
    fn a_page_without_parts_keeps_its_bytes() {
        let page = "<body><p>Hi</p>\r\n<!-- <site-part name=\"no\"></site-part> --></body>";

        assert_eq!(parts().fill(page).expect("read").expect("filled").html, page);
    }

    #[test]
    fn a_tag_has_to_be_right_to_be_filled() {
        for (page, message) in [
            ("<site-part></site-part>", "needs the name of a part"),
            ("<site-part name=\"Main nav\"></site-part>", "needs the name of a part"),
            (
                "<site-part name=\"menu\"></site-part>",
                "no part named \"menu\". It has: footer, header.",
            ),
            ("<site-part name=\"header\"/><p>x</p>", "has to be empty and closed"),
            ("<site-part name=\"header\">x</site-part>", "has to be empty and closed"),
            ("<p><site-part name=\"header\"></site-part></p>", "goes directly inside"),
            (
                "<table><tr><td><site-part name=\"header\"></site-part></td></tr></table>",
                "goes directly inside",
            ),
            (
                "<head><site-part name=\"header\"></site-part></head><body></body>",
                "goes directly inside",
            ),
            (
                "<site-part name=\"header\" class=\"x\"></site-part>",
                "class isn't allowed on <site-part>",
            ),
            (
                "<site-part name=\"header\"></site-part><site-part name=\"header\"></site-part>",
                "already uses the part \"header\"",
            ),
        ] {
            let found = refused(page);
            assert_eq!(found.len(), 1, "{page}: {found:?}");
            assert!(found[0].contains(message), "{page}: {found:?}");
        }
    }

    #[test]
    fn a_part_cant_repeat_an_id_from_the_page() {
        assert_eq!(
            refused("<p id=\"foot\">x</p>\n<site-part name=\"footer\"></site-part>"),
            [
                "In the part \"footer\", line 1: The id \"foot\" is already used elsewhere on the page. An id has to be unique across the page and its parts."
            ]
        );
    }

    #[test]
    fn a_rendered_part_has_its_own_ids_and_marks_the_current_page() {
        let html = parts()
            .render("<body><site-part name=\"header\"></site-part></body>", "/about")
            .expect("rendered");

        assert!(html.contains(r#"<header data-r2c2-id="header-a">"#));
        assert!(html.contains(r#"<a href="/" data-r2c2-id="header-b">Home</a>"#));
        assert!(html.contains(r#"<a href="/about" aria-current="page">About</a>"#));
    }

    #[test]
    fn a_part_has_to_stand_on_its_own() {
        for (part, expected) in [
            ("<div>\n<p>a<br></p>", "Line 1: <div> is never closed"),
            ("<div>\n<b>a</div>", "Line 2: <b> is never closed"),
            ("<p>a</p>\n</main>", "Line 2: </main> closes nothing"),
            (
                "<p>a</p><!-- oops",
                "Line 1: A comment, a tag, a <style> or a <textarea> is left open",
            ),
            (
                "<p class=\"a>b</p>",
                "Line 1: A comment, a tag, a <style> or a <textarea> is left open",
            ),
            (
                "<textarea>a</div>",
                "Line 1: A comment, a tag, a <style> or a <textarea> is left open",
            ),
            ("<title>a</title>", "Line 1: <title> doesn't belong in a part"),
            ("<body>a</body>", "Line 1: <body> doesn't belong in a part"),
            (
                "<site-part name=\"a\"></site-part>",
                "Line 1: <site-part> doesn't belong in a part",
            ),
        ] {
            let found = messages(&fragment_problems(part));
            assert_eq!(found.len(), 1, "{part}: {found:?}");
            assert!(found[0].starts_with(expected), "{part}: {found:?}");
        }
        for part in [
            "",
            "Just text",
            "<p>a<br>b</p><textarea></b></textarea><!-- c -->",
            "<IMG src=\"x\"><Div></dIV>",
        ] {
            assert_eq!(messages(&fragment_problems(part)), [""; 0], "{part}");
        }
    }
}
