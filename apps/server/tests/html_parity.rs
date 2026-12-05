//! Replays `packages/html` on the pages in `fixtures/html-parity.json`, written by
//! `packages/html/src/parity.test.ts`, and checks the Rust pipeline does the same.

use std::collections::HashMap;
use std::sync::LazyLock;

use app::html::{
    NodePipeline, Problem, ReleaseOptions, Severity, StructureIssue, assign_element_ids_with, build_release,
    check_page, survives_sanitiser,
};
use serde::Deserialize;

#[derive(Deserialize)]
struct Fixtures {
    themes: HashMap<String, String>,
    sanitise: Vec<SanitiseCase>,
    ids: Vec<IdsCase>,
    checks: Vec<CheckCase>,
    releases: Vec<ReleaseCase>,
}

#[derive(Deserialize)]
struct SanitiseCase {
    html: String,
    refused: bool,
}

#[derive(Deserialize)]
struct IdsCase {
    html: String,
    ids: Option<Vec<String>>,
    expected: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CheckCase {
    html: String,
    theme: String,
    invalid_classes: Vec<String>,
    structure: Vec<StructureIssue>,
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
    forms: Vec<Form>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ReleaseCase {
    draft: String,
    theme: String,
    canonical_url: Option<String>,
    sitekey: Option<String>,
    elements_url: String,
    invalid_classes: Vec<String>,
    structure: Vec<StructureIssue>,
    classes: Vec<String>,
    css: String,
    html: Option<String>,
    hash: Option<String>,
    css_hash: Option<String>,
    uses_elements: Option<bool>,
    #[serde(default)]
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
}

#[derive(Deserialize)]
struct Issue {
    line: u64,
    rule: String,
    message: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Form {
    name: String,
    fields: Vec<Field>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Field {
    name: String,
    r#type: String,
    required: bool,
    max_length: Option<u32>,
}

static FIXTURES: LazyLock<Fixtures> =
    LazyLock::new(|| serde_json::from_str(include_str!("fixtures/html-parity.json")).expect("valid fixtures"));

/// Gives the Rust pipeline the answers Node gave the TypeScript one.
struct Replay<'a> {
    invalid_classes: &'a [String],
    structure: &'a [StructureIssue],
    classes: &'a [String],
    css: &'a str,
}

impl NodePipeline for Replay<'_> {
    async fn invalid_classes(&self, _theme_css: &str, classes: &[String]) -> laravel::Result<Vec<String>> {
        Ok(classes
            .iter()
            .filter(|class| self.invalid_classes.contains(class))
            .cloned()
            .collect())
    }

    async fn compile_css(&self, _theme_css: &str, classes: &[String]) -> laravel::Result<String> {
        assert_eq!(classes, self.classes, "the classes sent to Tailwind");
        Ok(self.css.to_owned())
    }

    async fn validate_structure(&self, _html: &str) -> laravel::Result<Vec<StructureIssue>> {
        Ok(self.structure.to_vec())
    }
}

/// Forms as (name, fields), each field as (name, type, required, max length).
type Forms = Vec<(String, Vec<(String, String, bool, Option<u32>)>)>;

type Comparable = Vec<(u64, String, String)>;

/// Issues as (line, rule, message), in a fixed order: Rust reports lines but not columns.
fn comparable_issues(issues: &[Issue], html: &str) -> Comparable {
    let mut issues: Comparable = issues
        .iter()
        // The description is optional in Rust (spec 7.1), and its message says so.
        .filter(|issue| !(issue.rule == "page-description" && !html.contains(r#"name="description""#)))
        .map(|issue| (issue.line, issue.rule.clone(), issue.message.clone()))
        .collect();
    issues.sort();
    issues
}

fn comparable_problems(problems: &[Problem], severity: Severity) -> Comparable {
    let mut problems: Comparable = problems
        .iter()
        .filter(|problem| problem.kind.severity() == severity)
        .map(|problem| (problem.line, problem.kind.rule().to_owned(), problem.kind.to_string()))
        .collect();
    problems.sort();
    problems
}

#[test]
fn the_sanitiser_refuses_the_same_pages() {
    for case in &FIXTURES.sanitise {
        let html = assign_element_ids_with(&case.html, counter(None)).expect("ids");
        assert_eq!(!survives_sanitiser(&html), case.refused, "{}", case.html);
    }
}

#[test]
fn assigns_the_same_ids() {
    for case in &FIXTURES.ids {
        let html = assign_element_ids_with(&case.html, counter(case.ids.clone())).expect("ids");
        assert_eq!(html, case.expected, "{}", case.html);
    }
}

#[tokio::test]
async fn reports_the_same_issues_and_forms() {
    for case in &FIXTURES.checks {
        let node = Replay {
            invalid_classes: &case.invalid_classes,
            structure: &case.structure,
            classes: &[],
            css: "",
        };
        let theme = &FIXTURES.themes[&case.theme];
        let problems = match check_page(&case.html, theme, &node).await.expect("check") {
            Ok(checked) => {
                let expected: Forms = case
                    .forms
                    .iter()
                    .map(|form| {
                        let fields = form
                            .fields
                            .iter()
                            .map(|f| (f.name.clone(), f.r#type.clone(), f.required, f.max_length))
                            .collect();
                        (form.name.clone(), fields)
                    })
                    .collect();
                let actual: Forms = checked
                    .outline
                    .forms
                    .iter()
                    .map(|form| {
                        let fields = form
                            .fields
                            .iter()
                            .map(|f| (f.name.clone(), f.kind.clone(), f.required, f.max_length))
                            .collect();
                        (form.name.clone(), fields)
                    })
                    .collect();
                assert_eq!(actual, expected, "{}", case.html);
                checked.warnings
            }
            Err(problems) => problems,
        };

        assert_eq!(
            comparable_problems(&problems, Severity::Error),
            comparable_issues(&case.errors, &case.html),
            "errors for {}",
            case.html
        );
        assert_eq!(
            comparable_problems(&problems, Severity::Warning),
            comparable_issues(&case.warnings, &case.html),
            "warnings for {}",
            case.html
        );
    }
}

#[tokio::test]
async fn builds_the_same_release() {
    for case in &FIXTURES.releases {
        let node = Replay {
            invalid_classes: &case.invalid_classes,
            structure: &case.structure,
            classes: &case.classes,
            css: &case.css,
        };
        let css_url = |hash: &str| format!("/assets/{hash}.css");
        let options = ReleaseOptions {
            theme_css: &FIXTURES.themes[&case.theme],
            canonical_url: case.canonical_url.as_deref(),
            sitekey: case.sitekey.as_deref(),
            elements_url: &case.elements_url,
            css_url: &css_url,
        };

        match build_release(&case.draft, &options, &node).await.expect("release") {
            Ok(release) => {
                assert_eq!(Some(&release.html), case.html.as_ref(), "{}", case.draft);
                assert_eq!(Some(&release.hash), case.hash.as_ref());
                assert_eq!(Some(&release.css_hash), case.css_hash.as_ref());
                assert_eq!(Some(release.uses_elements), case.uses_elements);
                assert_eq!(release.draft_with_ids, case.draft);
                assert_eq!(
                    comparable_problems(&release.warnings, Severity::Warning),
                    comparable_issues(&case.warnings, &case.draft)
                );
            }
            Err(problems) => {
                assert!(case.html.is_none(), "refused {}: {problems:?}", case.draft);
                assert_eq!(
                    comparable_problems(&problems, Severity::Error),
                    comparable_issues(&case.errors, &case.draft),
                    "{}",
                    case.draft
                );
            }
        }
    }
}

fn counter(ids: Option<Vec<String>>) -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        let id = match &ids {
            Some(ids) => ids[n].clone(),
            None => format!("id{n}"),
        };
        n += 1;
        id
    }
}
