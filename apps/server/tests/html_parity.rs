//! Replays `packages/html` on the pages in `fixtures/html-parity.json`, written by
//! `packages/html/src/parity.test.ts`, and checks the Rust pipeline does the same.

mod common;

use app::html::{
    FormDefinition, Parts, Problem, ReleaseOptions, Severity, assign_element_ids_with, build_release, check_page,
    survives_sanitiser,
};
use common::html::{Replay, counter, css_url};
use common::parity::{FIXTURES, Issue};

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
            invalid_classes: case.invalid_classes.clone(),
            structure: case.structure.clone(),
            ..Replay::default()
        };
        let theme = &FIXTURES.themes[&case.theme];
        let problems = match check_page(&case.html, theme, &node).await.expect("check") {
            Ok(checked) => {
                let expected: Vec<FormDefinition> = case.forms.iter().map(|form| form.definition()).collect();
                assert_eq!(checked.outline.forms, expected, "{}", case.html);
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
            invalid_classes: case.invalid_classes.clone(),
            structure: case.structure.clone(),
            classes: Some(case.classes.clone()),
            css: case.css.clone(),
            ..Replay::default()
        };
        let options = ReleaseOptions {
            theme_css: &FIXTURES.themes[&case.theme],
            parts: &Parts::default(),
            held_media: None,
            path: "/",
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
