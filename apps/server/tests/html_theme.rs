mod common;

use app::html::{MAX_THEME_BYTES, ThemeProblem, check_theme};
use common::html::Replay;

const R2C2_THEME: &str = include_str!("../../../sites/r2c2/theme.css");

fn compiles() -> Replay {
    Replay::default()
}

#[tokio::test]
async fn tailwind_directives_are_not_syntax_errors() {
    let theme = "@theme { --color-*: initial; --color-ink: #111; }\n@custom-variant dark (&:where(.dark, .dark *));\n@utility btn { @apply px-4; }";

    assert_eq!(check_theme(theme, &compiles()).await.expect("check"), []);
    assert_eq!(check_theme(R2C2_THEME, &compiles()).await.expect("check"), []);
}

#[tokio::test]
async fn reports_every_syntax_error_with_its_line() {
    let theme = "@theme { --color-ink: #111; }\n.a {{ }\n@media (min-width: 1px { .b {} }";
    let node = Replay {
        theme_problem: Some("not asked".into()),
        ..Replay::default()
    };

    let problems = check_theme(theme, &node).await.expect("check");

    let lines: Vec<Option<u64>> = problems.iter().map(|problem| problem.line).collect();
    assert_eq!(lines, [Some(2), Some(3), Some(3)]);
    assert!(
        problems
            .iter()
            .all(|problem| problem.message.starts_with("The theme isn't valid CSS: "))
    );
}

#[tokio::test]
async fn passes_on_what_tailwind_says() {
    let node = Replay {
        theme_problem: Some("The theme doesn't compile: Cannot apply unknown utility class `nope`".into()),
        ..Replay::default()
    };

    let problems = check_theme(".a { @apply nope; }", &node).await.expect("check");

    assert_eq!(
        problems,
        [ThemeProblem {
            line: None,
            message: "The theme doesn't compile: Cannot apply unknown utility class `nope`".into(),
        }]
    );
    assert_eq!(
        problems[0].to_string(),
        "The theme doesn't compile: Cannot apply unknown utility class `nope`"
    );
}

#[tokio::test]
async fn refuses_a_theme_over_the_size_limit() {
    let theme = format!("/* {} */", "a".repeat(MAX_THEME_BYTES));

    let problems = check_theme(&theme, &compiles()).await.expect("check");

    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].to_string(), "The theme is over 100 KB.");
}
