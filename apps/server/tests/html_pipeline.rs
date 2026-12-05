mod common;

use app::html::{
    MAX_PAGE_BYTES, ProblemKind, ReleaseOptions, assign_element_ids, assign_element_ids_with, build_release,
    check_draft, check_page, components, hash_content, theme_tokens,
};
use common::html::{Replay, counter, css_url};

#[test]
fn ids_only_change_the_tags_that_get_one() {
    let html = "<body>\n<p class='lead'>Hi<br/></p>\n<p data-r2c2-id=\"kept\">&copy;</p></body>";

    assert_eq!(
        assign_element_ids_with(html, counter(None)).expect("ids"),
        "<body>\n<p class='lead' data-r2c2-id=\"id0\">Hi<br data-r2c2-id=\"id1\" /></p>\n<p data-r2c2-id=\"kept\">&copy;</p></body>"
    );
}

#[test]
fn random_ids_are_eight_base36_characters_and_stable() {
    let once = assign_element_ids("<p></p>").expect("ids");

    let id = once
        .strip_prefix(r#"<p data-r2c2-id=""#)
        .and_then(|rest| rest.strip_suffix(r#""></p>"#))
        .expect("an id");
    assert_eq!(id.len(), 8);
    assert!(
        id.bytes()
            .all(|byte| byte.is_ascii_digit() || byte.is_ascii_lowercase())
    );
    assert_eq!(assign_element_ids(&once).expect("ids"), once);
}

#[test]
fn hashes_like_packages_core() {
    assert_eq!(hash_content(""), "e3b0c44298fc1c14");
}

#[test]
fn reads_component_classes_from_the_theme() {
    let theme = "@theme { --color-ink: #111; }\n@utility btn { }\n@utility  card-lg{}\n@utility btn {}\n@utilityx {}";

    assert_eq!(components(theme), ["btn", "card-lg"]);
}

#[test]
fn reads_tokens_from_the_theme() {
    let theme = "@theme {\n  /* reset */\n  --color-*: initial;\n  --color-brand: #2f3bff;\n  --font-sans:\n    Archivo, system-ui;\n}\n@utility btn { color: var(--color-brand); }\n@theme inline { --radius-md: 6px }";

    let tokens: Vec<(String, String)> = theme_tokens(theme)
        .into_iter()
        .map(|token| (token.name, token.value))
        .collect();

    assert_eq!(
        tokens,
        [
            ("--color-brand".into(), "#2f3bff".into()),
            ("--font-sans".into(), "Archivo, system-ui".into()),
            ("--radius-md".into(), "6px".into()),
        ]
    );
    assert!(theme_tokens(include_str!("../../../sites/r2c2/theme.css")).len() > 30);
}

#[tokio::test]
async fn refuses_a_page_over_the_size_limit_without_parsing_it() {
    let html = format!("<title>T</title><p>{}</p>", "a".repeat(MAX_PAGE_BYTES));

    let problems = check_page(&html, "", &Replay::default())
        .await
        .expect("check")
        .expect_err("too big");

    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::PageSize);
    assert_eq!(problems[0].to_string(), "Line 1: The page is over 500 KB.");
}

#[tokio::test]
async fn a_head_without_an_end_tag_ends_where_the_body_starts() {
    let draft = "<html><head><title>Home</title>\n<body><h1 class=\"lead\" data-r2c2-id=\"h\">Hi</h1></body></html>";
    let options = ReleaseOptions {
        theme_css: "",
        canonical_url: None,
        sitekey: None,
        elements_url: "/_elements/abc.js",
        css_url: &css_url,
    };

    let node = Replay {
        classes: Some(vec!["lead".into()]),
        css: ".lead{}".into(),
        ..Replay::default()
    };

    let release = build_release(draft, &options, &node)
        .await
        .expect("release")
        .expect("no problems");

    assert_eq!(
        release.html,
        format!(
            "<!doctype html>\n<html><head><title>Home</title>\n<link rel=\"stylesheet\" href=\"/assets/{}.css\"><body><h1 class=\"lead\" data-r2c2-id=\"h\">Hi</h1></body></html>",
            release.css_hash
        )
    );
}

#[tokio::test]
async fn the_honeypot_field_name_is_refused_on_save() {
    let html =
        "<head><title>T</title></head>\n<site-form name=\"c\"><form>\n<input name=\"website\"></form></site-form>";

    let problems = check_page(html, "", &Replay::default())
        .await
        .expect("check")
        .expect_err("refused");

    let messages: Vec<String> = problems.iter().map(ToString::to_string).collect();
    assert_eq!(
        messages,
        [r#"Line 3: "website" is reserved; give this field another name."#]
    );
}

#[tokio::test]
async fn a_saved_draft_gets_ids_only_once_it_passes() {
    let node = Replay::default();

    let saved = check_draft("<head><title>Home</title></head><p>Hi</p>", "", &node)
        .await
        .expect("check")
        .expect("no problems");
    let refused = check_draft("<head></head><p>Hi</p>", "", &node).await.expect("check");

    assert_eq!(saved.outline.title, "Home");
    assert!(saved.draft_with_ids.contains("<p data-r2c2-id="));
    assert_eq!(refused.expect_err("no title")[0].kind, ProblemKind::PageTitle);
}

#[tokio::test]
async fn markup_the_rewriter_cant_read_one_way_is_a_problem() {
    let html = "<head><title>Home</title></head><select><title>x</title></select>";

    let problems = check_page(html, "", &Replay::default())
        .await
        .expect("check")
        .expect_err("refused");

    assert!(
        problems
            .iter()
            .any(|problem| problem.kind == ProblemKind::AmbiguousMarkup)
    );
}

#[test]
fn prefer_components_suggests_adding_one_when_the_theme_has_none() {
    let kind = |components: &[&str]| ProblemKind::PreferComponents {
        count: 9,
        components: components.iter().map(|c| (*c).to_owned()).collect(),
    };

    assert_eq!(
        kind(&["btn", "card"]).to_string(),
        "9 utility classes. Consider a component class like btn, card."
    );
    assert_eq!(
        kind(&[]).to_string(),
        "9 utility classes. Consider adding a component class for this to the site's theme."
    );
}
