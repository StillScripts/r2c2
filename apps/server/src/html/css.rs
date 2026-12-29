use std::convert::Infallible;
use std::sync::{Arc, RwLock};

use lightningcss::error::{Error, ParserError, PrinterError};
use lightningcss::rules::{CssRule, Location};
use lightningcss::selector::{Component, Selector};
use lightningcss::stylesheet::{ParserOptions, PrinterOptions, StyleAttribute, StyleSheet, ToCssResult};
use lightningcss::values::image::Image;
use lightningcss::values::url::Url;
use lightningcss::visit_types;
use lightningcss::visitor::{Visit, VisitTypes, Visitor};
use scraper::{ElementRef, Html};

use super::allowlist::{ASSETS_PREFIX, STYLE_TAG};
use super::hash_content;
use super::problem::{Problem, ProblemKind};

/// Functions Tailwind replaces while it compiles, which throw on a value it doesn't know.
const TAILWIND_FUNCTIONS: [&str; 4] = ["theme(", "--theme(", "--alpha(", "--spacing("];

/// A page's own CSS from one place: a `<style>` block or a `style` attribute.
#[derive(Debug, Default)]
pub struct PageCss {
    /// It as parsed and written back, so nothing it leaves open reaches the CSS after it.
    pub css: String,
    /// Lines count from 1 at the start of the CSS.
    pub problems: Vec<Problem>,
    /// Each image it loads, with its line.
    pub images: Vec<(u64, String)>,
    /// The class names its selectors use.
    pub classes: Vec<String>,
}

/// Reads the CSS an element on `line` brings, with lines counted in its page.
pub fn read_element_css(element: ElementRef<'_>, line: u64) -> PageCss {
    let is_block = element.value().name() == STYLE_TAG;
    let mut read = if is_block {
        read_style_block(&element.text().collect::<String>())
    } else {
        element.attr("style").map(read_style_attribute).unwrap_or_default()
    };
    let problem_lines = read.problems.iter_mut().map(|problem| &mut problem.line);
    for found in problem_lines.chain(read.images.iter_mut().map(|(line, _)| line)) {
        *found = if is_block { line + *found - 1 } else { line };
    }
    read
}

/// Reads what's in a `<style>` block.
pub fn read_style_block(css: &str) -> PageCss {
    let warnings = Warnings::default();
    match StyleSheet::parse(css, warnings.options()) {
        Ok(mut sheet) => {
            let mut found = PageCss::default();
            let Ok(()) = sheet.visit(&mut found);
            found.finish(css, &warnings, sheet.to_css(PrinterOptions::default()))
        }
        Err(error) => PageCss::unreadable(&error),
    }
}

/// Reads the value of a `style` attribute.
pub fn read_style_attribute(css: &str) -> PageCss {
    let warnings = Warnings::default();
    match StyleAttribute::parse(css, warnings.options()) {
        Ok(mut attribute) => {
            let mut found = PageCss::default();
            let Ok(()) = attribute.visit(&mut found);
            found.finish(css, &warnings, attribute.to_css(PrinterOptions::default()))
        }
        Err(error) => PageCss::unreadable(&error),
    }
}

/// The class that stands in for a `style` attribute with `declarations`, and its rule. Each
/// `:not()` matches every element and weighs as much as an id, so the rule beats the page's others,
/// as the attribute would.
pub fn inline_rule(declarations: &str) -> (String, String) {
    let class = format!("s-{}", hash_content(declarations));
    let rule = format!(".{class}:not(#\\#):not(#\\#):not(#\\#) {{ {declarations} }}");
    (class, rule)
}

/// An attribute's value as the browser reads it, given it as written in the page.
pub fn decode_attribute(value: &str) -> String {
    if !value.contains('&') {
        return value.to_owned();
    }
    let html = Html::parse_fragment(&format!("<i title=\"{}\"></i>", value.replace('"', "&quot;")));
    html.root_element()
        .descendent_elements()
        .find_map(|element| element.attr("title"))
        .unwrap_or(value)
        .to_owned()
}

impl PageCss {
    fn unreadable(error: &Error<ParserError>) -> Self {
        Self {
            problems: vec![syntax_problem(error)],
            ..Self::default()
        }
    }
}

/// Collects the errors `lightningcss` recovers from.
#[derive(Clone, Default)]
pub(super) struct Warnings<'i>(Arc<RwLock<Vec<Error<ParserError<'i>>>>>);

impl<'i> Warnings<'i> {
    pub(super) fn options(&self) -> ParserOptions<'i> {
        ParserOptions {
            error_recovery: true,
            warnings: Some(Arc::clone(&self.0)),
            ..ParserOptions::default()
        }
    }

    /// Without the at-rules `lightningcss` doesn't know, which each caller judges for itself.
    pub(super) fn errors(&self) -> Vec<Error<ParserError<'i>>> {
        let warnings = self.0.read().unwrap_or_else(|poisoned| poisoned.into_inner());
        warnings
            .iter()
            .filter(|warning| !matches!(warning.kind, ParserError::AtRuleInvalid(_)))
            .cloned()
            .collect()
    }
}

/// The line an error is on, from 1.
pub(super) fn error_line(error: &Error<ParserError>) -> Option<u64> {
    error.loc.as_ref().map(|loc| u64::from(loc.line) + 1)
}

fn syntax_problem(error: &Error<ParserError>) -> Problem {
    // These two parse only at the top of a block, but they're refused wherever they are.
    let kind = match error.kind {
        ParserError::UnexpectedImportRule => ProblemKind::CssAtRule { name: "import".into() },
        ParserError::UnexpectedNamespaceRule => ProblemKind::CssAtRule {
            name: "namespace".into(),
        },
        _ => ProblemKind::CssSyntax {
            message: error.kind.to_string(),
        },
    };
    Problem::new(error_line(error).unwrap_or(1), kind)
}

impl PageCss {
    fn finish(mut self, source: &str, warnings: &Warnings, printed: Result<ToCssResult, PrinterError>) -> Self {
        self.problems.extend(warnings.errors().iter().map(syntax_problem));
        self.problems.extend(tailwind_functions(source));
        match printed {
            Ok(printed) => self.css = printed.code,
            Err(error) => self.problems.push(Problem::new(
                1,
                ProblemKind::CssSyntax {
                    message: error.kind.to_string(),
                },
            )),
        }
        Problem::sort(&mut self.problems);
        self
    }

    fn at_rule(&mut self, loc: Location, name: &str) {
        self.problems.push(Problem::new(
            u64::from(loc.line) + 1,
            ProblemKind::CssAtRule { name: name.to_owned() },
        ));
    }
}

impl<'i> Visitor<'i> for PageCss {
    type Error = Infallible;

    fn visit_types(&self) -> VisitTypes {
        visit_types!(RULES | IMAGES | URLS | SELECTORS)
    }

    fn visit_rule(&mut self, rule: &mut CssRule<'i>) -> Result<(), Infallible> {
        match rule {
            CssRule::Import(rule) => self.at_rule(rule.loc, "import"),
            CssRule::Namespace(rule) => self.at_rule(rule.loc, "namespace"),
            CssRule::Unknown(rule) => self.at_rule(rule.loc, &rule.name),
            rule => rule.visit_children(self)?,
        }
        Ok(())
    }

    fn visit_image(&mut self, image: &mut Image<'i>) -> Result<(), Infallible> {
        // The derived visitor doesn't look inside `image-set()`.
        if let Image::ImageSet(set) = image {
            for option in &mut set.options {
                self.visit_image(&mut option.image)?;
            }
            return Ok(());
        }
        image.visit_children(self)
    }

    fn visit_url(&mut self, url: &mut Url<'i>) -> Result<(), Infallible> {
        // `Url` lines count from 1, unlike a rule's.
        let line = u64::from(url.loc.line).max(1);
        if url.url.starts_with(ASSETS_PREFIX) {
            self.images.push((line, url.url.to_string()));
        } else {
            self.problems.push(Problem::new(
                line,
                ProblemKind::CssUrl {
                    url: url.url.to_string(),
                },
            ));
        }
        Ok(())
    }

    fn visit_selector(&mut self, selector: &mut Selector<'i>) -> Result<(), Infallible> {
        for component in selector.iter_raw_match_order() {
            if let Component::Class(name) = component {
                self.classes.push(name.0.to_string());
            }
        }
        Ok(())
    }
}

/// Uses of Tailwind's functions outside comments and strings. Tailwind reads them in rules' conditions
/// as well as in values, which the parsed CSS doesn't give uniformly.
fn tailwind_functions(css: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    let mut line = 1;
    let mut previous = ' ';
    let mut rest = css;

    while let Some(c) = rest.chars().next() {
        let skipped = match c {
            '/' if rest.starts_with("/*") => rest[2..].find("*/").map_or(rest.len(), |end| end + 4),
            '"' | '\'' => string_length(rest, c),
            _ => {
                let starts_name = !(previous.is_alphanumeric() || matches!(previous, '-' | '_' | '\\'));
                let function = TAILWIND_FUNCTIONS.iter().find(|name| {
                    rest.get(..name.len())
                        .is_some_and(|start| start.eq_ignore_ascii_case(name))
                });
                if let (true, Some(name)) = (starts_name, function) {
                    problems.push(Problem::new(
                        line,
                        ProblemKind::CssFunction {
                            name: name.trim_end_matches('(').to_owned(),
                        },
                    ));
                }
                c.len_utf8()
            }
        };
        line += rest[..skipped].matches('\n').count() as u64;
        previous = c;
        rest = &rest[skipped..];
    }
    problems
}

/// How long the string that starts `css` is, quotes included. A line break ends one left open.
fn string_length(css: &str, quote: char) -> usize {
    let mut escaped = false;
    for (index, c) in css.char_indices().skip(1) {
        match c {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '\n' => return index,
            c if c == quote => return index + c.len_utf8(),
            _ => {}
        }
    }
    css.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn problems(css: &PageCss) -> Vec<String> {
        css.problems.iter().map(ToString::to_string).collect()
    }

    fn refused(css: &str) -> String {
        let read = read_style_block(css);
        assert_eq!(read.problems.len(), 1, "{css}: {:?}", read.problems);
        problems(&read).remove(0)
    }

    #[test]
    fn plain_css_is_fine() {
        let read = read_style_block(
            r#"/* theme(x) */
@property --turn { syntax: "<angle>"; inherits: false; initial-value: 0deg; }
@font-face { font-family: "Local"; src: local("Georgia"); }
@layer page { .hero { color: var(--color-brand); &:hover { color: red } } }
@media (min-width: 40rem) { .hero, a.wide > p { inset: 0; content: "theme(" } }
@supports (display: grid) { main { display: grid } }
@container (min-width: 20rem) { p { margin: 0 } }
@keyframes spin { to { rotate: 1turn } }
p { made-up: 3px; --anything: { a: b }; background: url("/assets/a.webp"), url(/assets/b.png) }"#,
        );

        assert_eq!(problems(&read), Vec::<String>::new());
        assert_eq!(
            read.images,
            vec![(9, "/assets/a.webp".to_owned()), (9, "/assets/b.png".to_owned())]
        );
        for class in ["hero", "wide"] {
            assert!(read.classes.iter().any(|name| name == class), "{:?}", read.classes);
        }
        for kept in [
            "@property --turn",
            "local(",
            "&:hover",
            "@keyframes spin",
            "made-up: 3px",
        ] {
            assert!(read.css.contains(kept), "{kept} is missing from {}", read.css);
        }
    }

    #[test]
    fn at_rules_that_load_css_or_belong_in_the_theme_are_refused() {
        for (css, name) in [
            ("\n@import url(https://evil.example/a.css);", "@import"),
            ("p{}\n@import \"a.css\";", "@import"),
            ("\n@namespace svg url(http://www.w3.org/2000/svg);", "@namespace"),
            ("\n@theme { --color-brand: red; }", "@theme"),
            ("\n@utility btn { color: red; }", "@utility"),
            ("p {\n@apply flex; }", "@apply"),
            ("\n@tailwind utilities;", "@tailwind"),
            ("@media print {\n@plugin \"x\"; }", "@plugin"),
        ] {
            let refusal = refused(css);
            assert!(refusal.starts_with(&format!("Line 2: {name} ")), "{css}: {refusal}");
        }
    }

    #[test]
    fn urls_have_to_be_site_images() {
        for css in [
            "p {\nbackground: url(https://evil.example/a.png) }",
            "p {\nbackground: URL(//evil.example/a.png) }",
            "p {\nbackground: url(data:image/svg+xml,x) }",
            "p {\nbackground: image-set(\"https://evil.example/a.png\" 1x) }",
            "p {\n--image: url(https://evil.example/a.png) }",
            "p {\nbackground: var(--a, url(https://evil.example/a.png)) }",
            "p {\nmade-up: url(https://evil.example/a.png) }",
            "p { a: b;\n&:hover { cursor: url(x.cur), auto } }",
            "@font-face {\nsrc: url(/fonts/a.woff2) }",
        ] {
            let refusal = refused(css);
            assert!(
                refusal.starts_with("Line 2: ") && refusal.contains("site media"),
                "{css}: {refusal}"
            );
        }
    }

    #[test]
    fn tailwind_functions_are_refused() {
        for css in [
            "p {\ncolor: theme(colors.red.500) }",
            "p {\ncolor: --theme(--color-red) }",
            "p {\ncolor: --alpha(red / 50%) }",
            "p {\nmargin: calc(--spacing(2) + 1px) }",
            "\n@media (min-width: theme(--breakpoint-md)) { p { margin: 0 } }",
        ] {
            let read = read_style_block(css);
            assert!(
                problems(&read)
                    .iter()
                    .any(|problem| problem.starts_with("Line 2: ") && problem.contains("Tailwind")),
                "{css}: {:?}",
                read.problems
            );
        }
    }

    #[test]
    fn broken_css_is_refused_and_cant_reach_what_follows() {
        assert!(refused("p { color: red }\n} a { color: red }").starts_with("Line 2: "));
        assert!(!problems(&read_style_attribute("color: red } body { color: blue")).is_empty());

        for css in [
            "p { color: red",
            "@media print { p { color: red",
            "p { --x: (a; color: red",
        ] {
            let read = read_style_block(css);
            let count = |c| read.css.matches(c).count();
            assert_eq!(count('{'), count('}'), "{}", read.css);
            assert_eq!(count('('), count(')'), "{}", read.css);
        }
    }

    #[test]
    fn a_style_attribute_is_a_list_of_declarations() {
        let read = read_style_attribute("COLOR: Red; --gap: 2px;\nbackground: url(/assets/a.webp) !important");
        assert_eq!(problems(&read), Vec::<String>::new());
        assert_eq!(read.images, vec![(2, "/assets/a.webp".to_owned())]);
        assert!(read.css.contains("!important"), "{}", read.css);

        assert!(!problems(&read_style_attribute("just words")).is_empty());
        assert!(!problems(&read_style_attribute("color: theme(x)")).is_empty());
        assert_eq!(read_style_attribute(" ").css, "");
    }

    #[test]
    fn attributes_are_decoded_as_the_browser_does() {
        assert_eq!(decode_attribute("font: &quot;A&quot;&#59; '\""), "font: \"A\"; '\"");
        assert_eq!(decode_attribute("a: \"b\""), "a: \"b\"");
    }
}
