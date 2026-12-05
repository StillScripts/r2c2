use app::html::{
    MAX_PAGE_BYTES, NodePipeline, ProblemKind, ReleaseOptions, StructureIssue, assign_element_ids,
    assign_element_ids_with, build_release, check_page, components, hash_content,
};

/// Node with a theme that compiles every class to nothing in particular.
struct Node;

impl NodePipeline for Node {
    async fn invalid_classes(&self, _theme_css: &str, _classes: &[String]) -> laravel::Result<Vec<String>> {
        Ok(vec![])
    }

    async fn compile_css(&self, _theme_css: &str, classes: &[String]) -> laravel::Result<String> {
        Ok(classes.join(","))
    }

    async fn validate_structure(&self, _html: &str) -> laravel::Result<Vec<StructureIssue>> {
        Ok(vec![])
    }
}

fn counter() -> impl FnMut() -> String {
    let mut n = 0;
    move || {
        n += 1;
        format!("id{n}")
    }
}

#[test]
fn ids_only_change_the_tags_that_get_one() {
    let html = "<body>\n<p class='lead'>Hi<br/></p>\n<p data-r2c2-id=\"kept\">&copy;</p></body>";

    assert_eq!(
        assign_element_ids_with(html, counter()).expect("ids"),
        "<body>\n<p class='lead' data-r2c2-id=\"id1\">Hi<br data-r2c2-id=\"id2\" /></p>\n<p data-r2c2-id=\"kept\">&copy;</p></body>"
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

#[tokio::test]
async fn refuses_a_page_over_the_size_limit_without_parsing_it() {
    let html = format!("<title>T</title><p>{}</p>", "a".repeat(MAX_PAGE_BYTES));

    let problems = check_page(&html, "", &Node).await.expect("check").expect_err("too big");

    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].kind, ProblemKind::PageSize);
    assert_eq!(problems[0].to_string(), "Line 1: The page is over 500 KB.");
}

#[tokio::test]
async fn a_head_without_an_end_tag_ends_where_the_body_starts() {
    let draft = "<html><head><title>Home</title>\n<body><h1 class=\"lead\" data-r2c2-id=\"h\">Hi</h1></body></html>";
    let css_url = |hash: &str| format!("/assets/{hash}.css");
    let options = ReleaseOptions {
        theme_css: "",
        canonical_url: None,
        sitekey: None,
        elements_url: "/_elements/abc.js",
        css_url: &css_url,
    };

    let release = build_release(draft, &options, &Node)
        .await
        .expect("release")
        .expect("no problems");

    assert_eq!(release.css, "lead");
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

    let problems = check_page(html, "", &Node).await.expect("check").expect_err("refused");

    let messages: Vec<String> = problems.iter().map(ToString::to_string).collect();
    assert_eq!(
        messages,
        [r#"Line 3: "website" is reserved; give this field another name."#]
    );
}
