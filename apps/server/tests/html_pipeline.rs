mod common;

use std::collections::HashSet;

use app::html::{
    MAX_PAGE_BYTES, Parts, ProblemKind, ReleaseOptions, ThemeToken, assign_element_ids, assign_element_ids_with,
    build_release, check_draft, check_page, check_theme, components, hash_content, theme_tokens,
};
use app::models::{Page, Site};
use common::html::{Replay, counter, css_url};
use laravel::model::create;
use laravel::str::Str;
use laravel::testing::prelude::*;

fn release_options(parts: &Parts) -> ReleaseOptions<'_> {
    ReleaseOptions {
        theme_css: "",
        parts,
        held_media: None,
        path: "/",
        canonical_url: None,
        sitekey: None,
        elements_url: "/_elements/abc.js",
        css_url: &css_url,
    }
}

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

    let token = |name: &str, value: &str| ThemeToken {
        name: name.into(),
        value: value.into(),
    };

    assert_eq!(
        theme_tokens(theme),
        [
            token("--color-brand", "#2f3bff"),
            token("--font-sans", "Archivo, system-ui"),
            token("--radius-md", "6px"),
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
    let parts = Parts::default();
    let options = release_options(&parts);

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
async fn a_pages_own_css_is_served_from_its_stylesheet() {
    let page = r#"<html><head><title>Home</title><style>
.hero { color: red }</style></head><body><h1 class="hero lead" style="font-family: &quot;Inter&quot;" data-r2c2-id="h">Hi</h1><p style="margin: 0" data-r2c2-id="a">1</p><p style="margin:0" data-r2c2-id="b">2</p><p style="" class="[&amp;_a]:flex" data-r2c2-id="c">3</p><site-part name="footer"></site-part></body></html>"#;
    let parts = Parts::from_iter([(
        "footer".to_owned(),
        "<style>.foot { background: url(/assets/a.webp)</style><p class=\"foot\" data-r2c2-id=\"f\">Us</p>".to_owned(),
    )]);
    let options = ReleaseOptions {
        held_media: Some(&HashSet::from(["/assets/a.webp".to_owned()])),
        ..release_options(&parts)
    };
    let node = Replay {
        css: "/* theme */\n".into(),
        ..Replay::default()
    };

    let release = build_release(page, &options, &node)
        .await
        .expect("release")
        .expect("no problems");

    assert!(
        !release.html.contains("style>") && !release.html.contains("style="),
        "{}",
        release.html
    );
    insta::assert_snapshot!(format!("{}\n\n{}", release.html, release.css));

    let unheld = ReleaseOptions {
        held_media: Some(&HashSet::new()),
        ..options
    };
    let problems = build_release(page, &unheld, &node)
        .await
        .expect("release")
        .expect_err("refused");
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind.rule(), "site-media");
    assert_eq!(problems[0].part.as_deref(), Some("footer"));
}

#[tokio::test]
async fn a_style_block_ends_where_the_browser_ends_it() {
    let page = "<html><head><title>Home</title></head><body><style>.a { color: red } /* </style><p data-r2c2-id=\"a\"> */ .b {}</p></body></html>";
    let parts = Parts::default();
    let options = release_options(&parts);

    let release = build_release(page, &options, &Replay::default())
        .await
        .expect("release")
        .expect("no problems");

    assert!(
        release.css.contains("color: red") && !release.css.contains(".b"),
        "{}",
        release.css
    );
    assert!(
        release.html.contains("<body><p data-r2c2-id=\"a\"> */ .b {}</p>"),
        "{}",
        release.html
    );
}

#[tokio::test]
async fn css_problems_are_on_the_line_they_were_written() {
    let html = "<html><head><title>Home</title>\n<style>\n.hero { color: red }\n@import \"a.css\";\n.hero { background: url(//evil.example/a.png) }\n</style></head>\n<body><h1 class=\"hero nope\" style=\"color: theme(x)\">Hi</h1><style media=\"print\"></style></body></html>";
    let node = Replay {
        invalid_classes: vec!["hero".into(), "nope".into()],
        ..Replay::default()
    };

    let problems = check_page(html, "", &node).await.expect("check").expect_err("refused");

    let messages: Vec<String> = problems
        .iter()
        .map(|p| format!("{} {}", p.line, p.kind.rule()))
        .collect();
    assert_eq!(
        messages,
        [
            "4 css-at-rule",
            "5 css-url",
            "7 css-function",
            "7 allowed-attributes",
            "7 unknown-class"
        ]
    );

    let fixed = "<html><head><title>Home</title><style>.hero { color: red }</style></head><body><h1 class=\"hero nope\">Hi</h1></body></html>";
    let checked = check_page(fixed, "", &node).await.expect("check").expect("fine");
    let warned: Vec<&ProblemKind> = checked.warnings.iter().map(|warning| &warning.kind).collect();
    assert_eq!(warned, [&ProblemKind::UnknownClass { class: "nope".into() }]);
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

    let saved = check_draft(
        "<head><title>Home</title></head><p>Hi</p>",
        &Parts::default(),
        "",
        &node,
    )
    .await
    .expect("check")
    .expect("no problems");
    let refused = check_draft("<head></head><p>Hi</p>", &Parts::default(), "", &node)
        .await
        .expect("check");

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

#[laravel::test]
async fn saves_the_r2c2_home_page_as_a_draft(_app: Application) -> laravel::Result<()> {
    let site = create!(Site::factory() {
        draft_css: include_str!("../../../sites/r2c2/theme.css"),
    })
    .await?;

    let (page, warnings) = Page::create_draft(
        &site,
        "/",
        include_str!("../../../sites/r2c2/index.html"),
        &Replay::default(),
    )
    .await?
    .expect("no errors");

    assert_eq!(warnings, []);
    assert!(!page.title.is_empty());
    assert!(page.draft_html.contains("data-r2c2-id="));

    Ok(())
}

/// The fenced ```{lang} block in the theme guide. apps/pipeline's tests check the same
/// example against the real Tailwind and html-validate; these check the Rust rules.
fn example(lang: &str) -> &'static str {
    app::guides::all()
        .iter()
        .find(|guide| guide.name == "site-theme")
        .expect("the theme guide")
        .body
        .between_first(&format!("```{lang}\n"), "```")
}

#[laravel::test]
async fn the_example_in_the_theme_guide_passes_the_checks(_app: Application) -> laravel::Result<()> {
    let theme = example("css");

    assert_eq!(check_theme(theme, &Replay::default()).await?, []);
    let site = create!(Site::factory() { draft_css: theme }).await?;
    let (_, warnings) = Page::create_draft(&site, "/", example("html"), &Replay::default())
        .await?
        .expect("no errors");
    assert_eq!(warnings, []);

    Ok(())
}

/// apps/pipeline's tests check the same samples against the real Tailwind and html-validate.
#[tokio::test]
async fn the_samples_in_the_guides_pass_the_checks() {
    for guide in app::guides::all() {
        let samples: Vec<&str> = guide.body.split("```html\n").skip(1).collect();
        assert!(!samples.is_empty(), "{}", guide.name);
        for block in samples {
            let sample = block.before("```");
            let heading = if sample.contains("<h1") { "" } else { "<h1>Title</h1>" };
            let page = if sample.starts_with("<!doctype html>") {
                sample.to_string()
            } else {
                format!("<html><head><title>T</title></head><body>{heading}{sample}</body></html>")
            };

            let checked = check_page(&page, example("css"), &Replay::default())
                .await
                .expect("check");

            assert_eq!(checked.expect("no errors").warnings, [], "{}: {sample}", guide.name);
        }
    }
}
