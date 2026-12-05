use app::html::{Change, FormDefinition, FormField, PageOutline, ProblemKind};

/// `body` with a title in front on the same line, so problem lines match the fixture's own.
fn page(body: &str) -> String {
    format!("<title>Home</title>{body}")
}

fn forms(body: &str) -> Vec<FormDefinition> {
    PageOutline::parse(&page(body)).expect("no problems").forms
}

fn problems(html: &str) -> Vec<(u64, String)> {
    PageOutline::parse(html)
        .expect_err("problems")
        .iter()
        .map(|problem| (problem.line, problem.kind.to_string()))
        .collect()
}

fn field(name: &str, kind: &str, required: bool, max_length: Option<u32>) -> FormField {
    FormField {
        name: name.into(),
        kind: kind.into(),
        required,
        max_length,
    }
}

// The cases below are copied from packages/html/src/forms.test.ts.

#[test]
fn reads_each_site_forms_fields() {
    let forms = forms(
        r#"
<site-form name="contact"><form>
  <input name="name" required>
  <input name="email" type="email" maxlength="200">
  <textarea name="message" required maxlength="2000"></textarea>
  <select name="topic"><option>A</option></select>
  <input type="hidden" name="extra"><input type="submit" name="go"><button>Send</button>
</form></site-form>"#,
    );

    assert_eq!(
        forms,
        vec![FormDefinition {
            name: "contact".into(),
            fields: vec![
                field("name", "text", true, None),
                field("email", "email", false, Some(200)),
                field("message", "textarea", true, Some(2000)),
                field("topic", "select", false, None),
            ],
        }]
    );
}

#[test]
fn ignores_fields_outside_a_site_form() {
    assert_eq!(forms(r#"<form><input name="q"></form>"#), vec![]);
}

#[test]
fn reports_each_form_problem_on_its_line() {
    let cases = [
        (
            r#"<site-form><input name="a"></site-form>"#,
            1,
            "<site-form> needs a name attribute.",
        ),
        (
            r#"<site-form name="Contact Us"><input name="a"></site-form>"#,
            1,
            r#"Form names use lowercase letters, numbers and hyphens, like "contact-us"."#,
        ),
        (
            "<site-form name=\"c\"></site-form>\n<site-form name=\"c\"></site-form>",
            2,
            r#"There's already a form named "c" on this page."#,
        ),
        (
            "<site-form name=\"c\">\n  <input></site-form>",
            2,
            "Fields in a form need a name attribute.",
        ),
        (
            "<site-form name=\"c\"><input name=\"a\">\n<input name=\"a\"></site-form>",
            2,
            r#"The form already has a field named "a"."#,
        ),
    ];

    for (body, line, message) in cases {
        assert_eq!(problems(&page(body)), vec![(line, message.to_owned())], "{body}");
    }
}

#[test]
fn reads_the_same_forms_as_the_typescript_extractor_on_the_r2c2_site() {
    let html = include_str!("../../../sites/r2c2/index.html");

    let outline = PageOutline::parse(html).expect("no problems");

    // From extractForms in packages/html on the same file.
    assert_eq!(
        outline.forms,
        vec![FormDefinition {
            name: "contact".into(),
            fields: vec![
                field("name", "text", true, Some(200)),
                field("email", "email", true, Some(200)),
                field("message", "textarea", true, Some(5000)),
            ],
        }]
    );
}

#[test]
fn keeps_the_type_as_written() {
    let forms = forms(r#"<site-form name="c"><input name="a" type="EMAIL"><input name="b" type="HIDDEN"></site-form>"#);

    let kinds: Vec<&str> = forms[0].fields.iter().map(|field| field.kind.as_str()).collect();
    assert_eq!(kinds, ["EMAIL", "HIDDEN"]);
}

#[test]
fn reads_maxlength_like_javascripts_number() {
    let cases = [
        ("200", Some(200)),
        (" 12 ", Some(12)),
        ("", Some(0)),
        ("1e3", Some(1000)),
        ("0x10", Some(16)),
        ("12.0", Some(12)),
        ("12.5", None),
        ("ten", None),
        ("-5", None),
        ("0x+10", None),
    ];

    for (value, expected) in cases {
        let forms = forms(&format!(
            r#"<site-form name="c"><input name="a" maxlength="{value}"></site-form>"#
        ));
        assert_eq!(forms[0].fields[0].max_length, expected, "{value:?}");
    }
}

#[test]
fn reads_the_title_and_description() {
    let outline = PageOutline::parse(
        r#"<html><head><title> Home </title><meta name="description" content=" The home page "></head></html>"#,
    )
    .expect("no problems");

    assert_eq!(outline.title, "Home");
    assert_eq!(outline.description.as_deref(), Some("The home page"));
}

#[test]
fn the_description_is_optional() {
    let outline = PageOutline::parse("<title>Home</title>").expect("no problems");

    assert_eq!(outline.description, None);
}

#[test]
fn a_page_needs_one_non_empty_title() {
    let message = "The page needs one non-empty <title>.".to_owned();

    for html in ["<p>Hi</p>", "<title> </title>", "<title>A</title><title>B</title>"] {
        assert_eq!(problems(html), vec![(1, message.clone())], "{html}");
    }
}

#[test]
fn a_description_needs_content_and_only_one() {
    let message = r#"The page can have one <meta name="description">, and it needs content."#.to_owned();

    assert_eq!(
        problems(&page("\n<meta name=\"description\" content=\"\">")),
        vec![(2, message.clone())]
    );
    assert_eq!(
        problems(&page(
            "<meta name=\"description\" content=\"A\">\n\n<meta name=\"description\" content=\"B\">"
        )),
        vec![(3, message)]
    );
}

#[test]
fn returns_every_problem_in_line_order_under_the_typescript_rules() {
    let problems = PageOutline::parse("<site-form>\n<input></site-form>").expect_err("problems");

    let kinds: Vec<&ProblemKind> = problems.iter().map(|problem| &problem.kind).collect();
    assert_eq!(
        kinds,
        [
            &ProblemKind::PageTitle,
            &ProblemKind::FormWithoutName,
            &ProblemKind::FieldWithoutName
        ]
    );
    let rules: Vec<&str> = kinds.iter().map(|kind| kind.rule()).collect();
    assert_eq!(rules, ["page-title", "site-form", "site-form"]);
}

#[test]
fn a_problem_reads_as_its_line_and_message() {
    let problem = &PageOutline::parse("<p>Hi</p>").expect_err("problems")[0];

    assert_eq!(problem.to_string(), "Line 1: The page needs one non-empty <title>.");
}

fn outline(title: &str, description: Option<&str>, forms: &[(&str, &[&str])]) -> PageOutline {
    PageOutline {
        title: title.into(),
        description: description.map(Into::into),
        forms: forms
            .iter()
            .map(|(name, fields)| FormDefinition {
                name: (*name).into(),
                fields: fields
                    .iter()
                    .map(|field| self::field(field, "text", false, None))
                    .collect(),
            })
            .collect(),
    }
}

#[test]
fn an_unchanged_outline_has_no_changes() {
    let outline = outline("Home", Some("Hi"), &[("contact", &["email"])]);

    assert_eq!(outline.changes_since(&outline.clone()), vec![]);
}

#[test]
fn lists_what_changed_since_the_previous_outline() {
    let previous = outline(
        "Home",
        None,
        &[("contact", &["email", "phone"]), ("newsletter", &["email"])],
    );
    let current = outline(
        "Welcome",
        Some("Hi"),
        &[("contact", &["email", "message"]), ("quote", &["email"])],
    );

    assert_eq!(
        current.changes_since(&previous),
        vec![
            Change::TitleChanged {
                from: "Home".into(),
                to: "Welcome".into(),
            },
            Change::DescriptionChanged,
            Change::FieldAdded {
                form: "contact".into(),
                field: "message".into(),
            },
            Change::FieldRemoved {
                form: "contact".into(),
                field: "phone".into(),
            },
            Change::FormAdded { form: "quote".into() },
            Change::FormRemoved {
                form: "newsletter".into(),
            },
        ]
    );
}
