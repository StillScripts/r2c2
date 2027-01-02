use app::models::{AccessToken, Domain, Media, Membership, Page, Role, Site, User};
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::{create, joined};
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use rmcp::model::SkillResource;
use serde_json::{Value, json};

const HOME: &str = r#"<!doctype html>
<html>
<head>
<title>Harbour Bakery</title>
</head>
<body>
<main class="p-4 shadow-glow"><h1>Fresh bread</h1></main>
</body>
</html>"#;

/// Calls `tool` with `arguments` as the holder of `token`.
fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> TestRequest {
    mcp(app, token, call_tool_with(tool, arguments))
}

/// Answers in place of the pipeline Worker: the theme compiles every class but `shadow-glow`,
/// the structure rules pass, a page compiles to a fixed stylesheet, and a theme compiles unless it
/// uses `@apply nope`.
fn fake_pipeline() -> HttpFake {
    client::fake()
        .with("pipeline.test/*", |request: &Request| {
            let request = request.data();
            match request["request"].as_str() {
                Some("invalidClasses") => json!(
                    request["classes"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .filter(|class| *class == "shadow-glow")
                        .collect::<Vec<_>>()
                ),
                Some("validateStructure") => json!([]),
                Some("compileCss") => json!(".p-4 { padding: 1rem; }"),
                Some("themeProblem") => match request["theme"].as_str() {
                    Some(css) if css.contains("@apply nope") => json!("The theme doesn't compile: nope"),
                    _ => Value::Null,
                },
                other => panic!("unexpected request {other:?}"),
            }
        })
        .prevent_stray_requests()
}

/// A user on a new site with `role`, their site, and their token.
async fn member(role: Role) -> laravel::Result<(User, Site, String)> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    user.sites().attach((&site, joined!(Membership { role }))).await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    Ok((user, site, token))
}

/// The hints a tool gives, which assistants use to decide when to ask first: whether it only reads,
/// whether it can overwrite, remove or take away access, and whether it reaches the public internet
/// or changes what anyone can see there.
type Hints = [Option<bool>; 3];

const READS: Hints = [Some(true), Some(false), Some(false)];
const ADDS: Hints = [Some(false), Some(false), Some(false)];
const ADDS_PUBLICLY: Hints = [Some(false), Some(false), Some(true)];
const CHANGES: Hints = [Some(false), Some(true), Some(false)];
const CHANGES_PUBLICLY: Hints = [Some(false), Some(true), Some(true)];

/// An MCP request from an assistant holding `token`, which streamable HTTP has accept both
/// JSON and an event stream.
fn mcp(app: &Application, token: &str, message: Value) -> TestRequest {
    app.post("/api/mcp")
        .token(token)
        .json(message)
        .header("accept", "application/json, text/event-stream")
}

fn call_tool(name: &str) -> Value {
    call_tool_with(name, json!({}))
}

fn call_tool_with(name: &str, arguments: Value) -> Value {
    json!({
        "jsonrpc": "2.0",
        "id": 1,
        "method": "tools/call",
        "params": { "name": name, "arguments": arguments },
    })
}

#[laravel::test]
async fn the_endpoint_needs_an_access_token(app: Application) {
    app.post("/api/mcp")
        .json(call_tool("list_sites"))
        .await
        .assert_unauthorized();
    app.post("/api/mcp")
        .token("loft_not-a-real-token")
        .json(call_tool("list_sites"))
        .await
        .assert_unauthorized();
}

fn guide_names() -> Vec<&'static str> {
    app::guides::all().iter().map(|guide| guide.name).collect()
}

/// A request in the MCP version that skills need, which has no `initialize` and names what it's for
/// in headers.
fn modern(app: &Application, token: &str, method: &str, mut params: Value) -> TestRequest {
    const VERSION: &str = "2026-07-28";
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": VERSION,
        "io.modelcontextprotocol/clientCapabilities": {},
    });
    let name = params["uri"].as_str().unwrap_or_default().to_owned();
    let request = mcp(
        app,
        token,
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params }),
    )
    .header("mcp-protocol-version", VERSION)
    .header("mcp-method", method);
    if method == "resources/read" {
        request.header("mcp-name", &name)
    } else {
        request
    }
}

#[laravel::test]
async fn an_assistant_can_load_the_guides_as_skills(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;
    let ask = async |method: &str, params: Value| {
        modern(&app, &token, method, params).await.assert_ok().json()["result"].clone()
    };

    let server = ask("server/discover", json!({})).await;
    assert!(server["capabilities"]["resources"].is_object(), "{server}");
    assert!(server["capabilities"]["extensions"]["io.modelcontextprotocol/skills"].is_object());

    let list = ask("skills/list", json!({})).await;
    assert_eq!(list["ttlMs"], 3_600_000);
    assert_eq!(list["cacheScope"], "public");
    let skills = list["skills"].as_array().expect("skills");
    let names: Vec<_> = skills.iter().map(|skill| &skill["frontmatter"]["name"]).collect();
    assert_eq!(names, guide_names());

    let resources = ask("resources/list", json!({})).await;
    assert_eq!(resources["resources"].as_array().map(Vec::len), Some(skills.len()));

    for skill in skills {
        let uri = json!({ "uri": skill["uri"] });
        assert_eq!(&ask("skills/get", uri.clone()).await["skill"], skill);

        let read = ask("resources/read", uri).await;
        let text = read["contents"][0]["text"].as_str().expect("text");
        let file: SkillResource = serde_json::from_value(skill["resources"][0].clone())?;
        file.verify(text.as_bytes()).expect("the listed file");

        let name = &skill["frontmatter"]["name"];
        let tool = call(&app, &token, "get_guide", json!({ "name": name })).await.json();
        let guide = tool["result"]["content"][0]["text"].as_str().expect("a guide");
        assert!(guide.starts_with("# ") && text.ends_with(guide), "{guide}");
    }

    for method in ["skills/get", "resources/read"] {
        let unknown = modern(&app, &token, method, json!({ "uri": "skill://nope/SKILL.md" }))
            .await
            .json();
        assert!(unknown["error"]["message"].is_string(), "{method}: {unknown}");
    }

    Ok(())
}

#[laravel::test]
async fn an_assistant_without_skills_reads_the_guides_with_tools(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "ChatGPT").await?;

    let list = answer(call(&app, &token, "list_guides", json!({}))).await;
    assert_eq!(list["guides"][0]["name"], "faq-section");
    assert!(list["guides"][0]["description"].is_string());
    assert_eq!(
        refusal(call(&app, &token, "get_guide", json!({ "name": "footer" }))).await,
        format!(
            "There's no guide named \"footer\". There are: {}.",
            guide_names().join(", ")
        )
    );

    Ok(())
}

#[laravel::test]
async fn an_assistant_can_connect_and_find_the_tools(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    mcp(
        &app,
        &token,
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": { "name": "test", "version": "1" },
            },
        }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.serverInfo.name", "loft")
    .assert_json_path("result.instructions", app::mcp::INSTRUCTIONS);

    let tools = mcp(
        &app,
        &token,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await
    .assert_ok()
    .json();
    let hints: Vec<_> = tools["result"]["tools"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|tool| {
            let hint = |name: &str| tool["annotations"][name].as_bool();
            (
                tool["name"].as_str().unwrap_or_default(),
                [hint("readOnlyHint"), hint("destructiveHint"), hint("openWorldHint")],
            )
        })
        .collect();
    assert_eq!(
        hints,
        [
            ("add_domain", ADDS_PUBLICLY),
            ("add_member", ADDS),
            ("change_member_role", CHANGES),
            ("check_page", READS),
            ("create_page", ADDS),
            ("create_site", ADDS_PUBLICLY),
            ("delete_media", CHANGES_PUBLICLY),
            ("delete_part", CHANGES),
            ("finish_upload", ADDS_PUBLICLY),
            ("get_guide", READS),
            ("get_page", READS),
            ("get_page_history", READS),
            ("get_part", READS),
            ("get_theme", READS),
            ("import_image", ADDS_PUBLICLY),
            ("launch_site", CHANGES_PUBLICLY),
            ("list_domains", READS),
            ("list_guides", READS),
            ("list_media", READS),
            ("list_members", READS),
            ("list_pages", READS),
            ("list_parts", READS),
            ("list_sites", READS),
            ("preview_page", ADDS_PUBLICLY),
            ("publish_page", CHANGES_PUBLICLY),
            ("publish_part", CHANGES_PUBLICLY),
            ("remove_domain", CHANGES_PUBLICLY),
            ("remove_member", CHANGES),
            ("rename_site", CHANGES),
            ("request_upload", ADDS),
            ("rollback_page", CHANGES_PUBLICLY),
            ("rollback_part", CHANGES_PUBLICLY),
            ("save_part", CHANGES),
            ("set_primary_domain", CHANGES_PUBLICLY),
            ("unpublish_page", CHANGES_PUBLICLY),
            ("update_page", CHANGES),
            ("update_theme", CHANGES),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn list_sites_returns_only_the_callers_sites(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let shop = create!(Site::factory() { name: "Shop" }).await?;
    let blog = create!(Site::factory() { name: "Blog" }).await?;
    let hidden = create!(Site::factory() { name: "Hidden" }).await?;
    user.sites()
        .attach((&shop, joined!(Membership { role: Role::Owner })))
        .await?;
    user.sites()
        .attach((&blog, joined!(Membership { role: Role::Editor })))
        .await?;
    stranger
        .sites()
        .attach((&hidden, joined!(Membership { role: Role::Owner })))
        .await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    mcp(&app, &token, call_tool("list_sites"))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent.sites",
            json!([
                { "name": "Blog", "slug": blog.slug, "role": "editor" },
                { "name": "Shop", "slug": shop.slug, "role": "owner" },
            ]),
        );

    Ok(())
}

#[laravel::test]
async fn using_a_token_records_when(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (access_token, token) = AccessToken::issue(&user, "Claude Code").await?;
    assert!(access_token.last_used_at.is_none());

    mcp(&app, &token, call_tool("list_sites")).await.assert_ok();

    let access_token = AccessToken::find_or_fail(access_token.id).await?;
    assert!(access_token.last_used_at.is_some());
    assert_ne!(access_token.token_hash, token);

    Ok(())
}

#[laravel::test]
async fn create_site_makes_a_site_the_caller_owns(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    call(&app, &token, "create_site", json!({ "name": "  Harbour Bakery " }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent",
            json!({ "name": "Harbour Bakery", "slug": "harbour-bakery", "role": "owner" }),
        );

    let sites = user.sites().joined().get().await?;
    assert_eq!(sites.len(), 1);
    assert_eq!(sites[0].name, "Harbour Bakery");
    assert_eq!(sites[0].join.role, Role::Owner);
    let address = Domain::first_where(Domain::site_id.eq(sites[0].id))
        .await?
        .expect("an address");
    assert_eq!(address.hostname, "harbour-bakery.localhost");
    assert!(address.verified_at.is_some());
    assert_eq!(sites[0].revision, 1);

    Ok(())
}

#[laravel::test]
async fn create_site_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    call(&app, &token, "create_site", json!({ "name": "   " }))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .assert_json_path("result.content.0.text", "A site needs a name of 1 to 255 characters.");
    mcp(&app, &token, call_tool("create_site"))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true);

    assert_eq!(Site::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_assistant_can_create_a_page_and_read_it_back(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;

    let created = call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/", "html": HOME }),
    )
    .await;

    let page = Page::at(site.id, "/").await?.expect("a page");
    let updated_at = json!(page.updated_at);
    created.assert_ok().assert_json_path(
        "result.structuredContent",
        json!({
            "slug": "harbour-bakery",
            "path": "/",
            "title": "Harbour Bakery",
            "live": false,
            "live_path": null,
            "unpublished_changes": true,
            "updated_at": updated_at,
            "warnings": [
                "Line 7: shadow-glow doesn't match anything in this site's theme, so it has no effect. (unknown-class)"
            ],
        }),
    );

    call(&app, &token, "get_page", json!({ "site": site.slug, "path": "/" }))
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.title", "Harbour Bakery")
        .assert_json_path("result.structuredContent.description", Value::Null)
        .assert_json_path("result.structuredContent.html", page.draft_html.as_str());
    assert_eq!(page.draft_html.matches("data-r2c2-id=").count(), 2);

    call(&app, &token, "list_pages", json!({ "site": site.slug }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent.pages",
            json!([{ "slug": "harbour-bakery", "path": "/", "title": "Harbour Bakery", "live": false, "live_path": null, "unpublished_changes": true, "updated_at": updated_at }]),
        );

    Ok(())
}

#[laravel::test]
async fn a_page_with_errors_is_refused_until_fixed(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Owner).await?;
    let broken = HOME.replace("<h1>Fresh bread</h1>", r#"<img src="/assets/bread.jpg">"#);

    call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/", "html": broken }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", true)
    .assert_json_path(
        "result.content.0.text",
        "The page wasn't saved. Fix these errors and try again:\n\
         Line 7: Images need alt text describing them. (img-alt)\n\
         \n\
         These warnings don't block a save:\n\
         Line 7: shadow-glow doesn't match anything in this site's theme, so it has no effect. (unknown-class)",
    );
    assert_eq!(Page::query().count().await?, 0);

    let fixed = broken.replace("<img ", r#"<img alt="A loaf" "#);
    call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/", "html": fixed }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.path", "/");
    assert_eq!(Page::query().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn update_page_replaces_the_draft_and_moves_the_page(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;
    call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/bakery", "html": HOME }),
    )
    .await
    .assert_ok();
    let page = Page::at(site.id, "/bakery").await?.expect("a page");
    let edited = page.draft_html.replace("Harbour Bakery", "Harbour Bakehouse");

    call(
        &app,
        &token,
        "update_page",
        json!({ "site": site.slug, "path": "/bakery", "html": edited, "new_path": " /About " }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.path", "/about")
    .assert_json_path("result.structuredContent.title", "Harbour Bakehouse");

    let saved = Page::find_or_fail(page.id).await?;
    assert_eq!(saved.path, "/about");
    assert_eq!(saved.draft_html, edited);

    call(
        &app,
        &token,
        "update_page",
        json!({ "site": site.slug, "path": "/about" }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", true)
    .assert_json_path("result.content.0.text", "Give the page new html, a new_path, or both.");
    call(
        &app,
        &token,
        "update_page",
        json!({ "site": site.slug, "path": "/bakery", "new_path": "/x" }),
    )
    .await
    .assert_ok()
    .assert_json_path(
        "result.content.0.text",
        "There's no page at /bakery. list_pages gives the site's pages.",
    );
    call(
        &app,
        &token,
        "update_page",
        json!({ "site": site.slug, "path": "/about", "new_path": "/about_us" }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", true);

    Ok(())
}

#[laravel::test]
async fn a_taken_path_is_refused_but_a_taken_title_is_not(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Owner).await?;
    let create = |path: &str, title: &str| {
        call_tool_with(
            "create_page",
            json!({ "site": site.slug, "path": path, "html": HOME.replace("Harbour Bakery", title) }),
        )
    };
    mcp(&app, &token, create("/", "Home")).await.assert_ok();

    mcp(&app, &token, create("/", "Other"))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .assert_json_path(
            "result.content.0.text",
            "Another page on this site already has that path.",
        );
    mcp(&app, &token, create("/home", "Home"))
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.path", "/home");

    Ok(())
}

#[laravel::test]
async fn check_page_reports_problems_without_saving(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;
    let broken = HOME.replace("<title>Harbour Bakery</title>", "");

    call(&app, &token, "check_page", json!({ "site": site.slug, "html": broken }))
    .await
    .assert_ok()
    .assert_json_path(
        "result.structuredContent",
        json!({
            "errors": ["Line 1: The page needs one non-empty <title>. (page-title)"],
            "warnings": [
                "Line 7: shadow-glow doesn't match anything in this site's theme, so it has no effect. (unknown-class)"
            ],
        }),
    );
    assert_eq!(Page::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_failed_tool_gives_the_request_id_its_log_lines_carry(app: Application) -> laravel::Result<()> {
    let _pipeline = client::fake()
        .with("pipeline.test/*", client::response().status(500).body("Tailwind threw"))
        .prevent_stray_requests();
    let (_, site, token) = member(Role::Editor).await?;

    call(&app, &token, "check_page", json!({ "site": site.slug, "html": HOME }))
        .header("x-request-id", "report-42")
        .await
        .assert_json_path(
            "error.message",
            "Something went wrong on our side. Try again. Error id: report-42.",
        );

    Ok(())
}

#[laravel::test]
async fn the_page_tools_refuse_a_site_the_caller_isnt_on(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, _, token) = member(Role::Owner).await?;
    let site = Site::factory().create().await?;
    create!(Page::factory() { site: &site, path: "/" }).await?;
    let refused = format!(
        r#"You have no site "{}". list_sites gives the ones you can work on."#,
        site.slug
    );

    for (tool, arguments) in [
        ("list_pages", json!({ "site": site.slug })),
        ("get_page", json!({ "site": site.slug, "path": "/" })),
        (
            "create_page",
            json!({ "site": site.slug, "path": "/new", "html": HOME }),
        ),
        ("update_page", json!({ "site": site.slug, "path": "/", "html": HOME })),
        ("check_page", json!({ "site": site.slug, "html": HOME })),
        ("get_theme", json!({ "site": site.slug })),
        ("update_theme", json!({ "site": site.slug, "css": "" })),
        ("preview_page", json!({ "site": site.slug, "path": "/" })),
        ("publish_page", json!({ "site": site.slug, "path": "/" })),
        ("rollback_page", json!({ "site": site.slug, "path": "/" })),
        ("unpublish_page", json!({ "site": site.slug, "path": "/" })),
        ("get_page_history", json!({ "site": site.slug, "path": "/" })),
    ] {
        mcp(&app, &token, call_tool_with(tool, arguments))
            .await
            .assert_ok()
            .assert_json_path("result.isError", true)
            .assert_json_path("result.content.0.text", refused.as_str());
    }
    assert_eq!(Page::query().count().await?, 1);

    Ok(())
}

const THEME: &str =
    "@theme {\n  --color-*: initial;\n  --color-brand: #2f3bff;\n}\n@utility btn { color: var(--color-brand); }";

#[laravel::test]
async fn an_owner_sets_up_the_theme_and_pages_use_it(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Owner).await?;

    call(&app, &token, "get_theme", json!({ "site": site.slug }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent",
            json!({ "css": "", "components": [], "tokens": [] }),
        );

    let classes = json!({
        "components": ["btn"],
        "tokens": [{ "name": "--color-brand", "value": "#2f3bff" }],
    });
    call(&app, &token, "update_theme", json!({ "site": site.slug, "css": THEME }))
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent", classes);
    call(&app, &token, "get_theme", json!({ "site": site.slug }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent",
            json!({
                "css": THEME,
                "components": ["btn"],
                "tokens": [{ "name": "--color-brand", "value": "#2f3bff" }],
            }),
        );
    assert_eq!(Site::find_or_fail(site.id).await?.draft_css, THEME);

    Ok(())
}

#[laravel::test]
async fn a_theme_that_doesnt_compile_is_refused(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Owner).await?;

    for (css, message) in [
        (
            ".a { @apply nope; }",
            "The theme wasn't saved. Fix these and try again:\nThe theme doesn't compile: nope",
        ),
        (
            ".a { color: red; }\n.b {{ }",
            "The theme wasn't saved. Fix these and try again:\nLine 2: The theme isn't valid CSS: Unexpected end of input.",
        ),
    ] {
        call(&app, &token, "update_theme", json!({ "site": site.slug, "css": css }))
            .await
            .assert_ok()
            .assert_json_path("result.isError", true)
            .assert_json_path("result.content.0.text", message);
    }
    assert_eq!(Site::find_or_fail(site.id).await?.draft_css, "");

    Ok(())
}

#[laravel::test]
async fn an_editor_reads_the_theme_but_cant_change_it(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;

    call(&app, &token, "get_theme", json!({ "site": site.slug }))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false);
    call(&app, &token, "update_theme", json!({ "site": site.slug, "css": THEME }))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .assert_json_path("result.content.0.text", "Only the site's owners can change its theme.");
    assert_eq!(Site::find_or_fail(site.id).await?.draft_css, "");

    Ok(())
}

#[laravel::test]
async fn an_editor_publishes_rolls_back_and_unpublishes_a_page(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (user, site, token) = member(Role::Editor).await?;
    let page = |path: &str| json!({ "site": site.slug, "path": path });
    call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/", "html": HOME }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", false);

    let first = call(&app, &token, "publish_page", page("/"))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .assert_json_path("result.structuredContent.live", true)
        .assert_json_path("result.structuredContent.live_path", "/")
        .json();
    let first = first["result"]["structuredContent"]["version"]
        .as_str()
        .expect("a version")
        .to_owned();

    let welcome = HOME.replace("Fresh bread", "Warm bread");
    call(
        &app,
        &token,
        "update_page",
        json!({ "site": site.slug, "path": "/", "html": welcome }),
    )
    .await
    .assert_ok();
    call(&app, &token, "publish_page", page("/")).await.assert_ok();

    call(&app, &token, "rollback_page", page("/"))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .assert_json_path("result.structuredContent.version", first.as_str());
    call(
        &app,
        &token,
        "rollback_page",
        json!({ "site": site.slug, "path": "/", "version": first }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", true)
    .assert_json_path("result.content.0.text", "That version is already live.");

    call(&app, &token, "unpublish_page", page("/"))
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.live", false);

    let history = call(&app, &token, "get_page_history", page("/"))
        .await
        .assert_ok()
        .json();
    let releases = &history["result"]["structuredContent"]["releases"];
    assert_eq!(releases.as_array().map(Vec::len), Some(4));
    assert_eq!(releases[0]["version"], Value::Null);
    assert_eq!(releases[0]["path"], "/");
    assert_eq!(releases[1]["version"], first.as_str());
    assert_eq!(releases[1]["title"], "Harbour Bakery");
    assert_eq!(releases[1]["by"], user.name.as_str());

    Ok(())
}

#[laravel::test]
async fn an_editor_previews_a_draft_without_publishing_it(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;
    let page = json!({ "site": site.slug, "path": "/" });
    let create = json!({ "site": site.slug, "path": "/", "html": HOME });
    call(&app, &token, "create_page", create).await.assert_ok();
    let slug = Page::query().first().await?.expect("a page").slug;
    let preview = async || {
        let answer = call(&app, &token, "preview_page", page.clone())
            .await
            .assert_ok()
            .assert_json_path("result.isError", false)
            .json();
        answer["result"]["structuredContent"].clone()
    };

    let first = preview().await;
    let hash = first["hash"].as_str().expect("a hash").to_owned();
    assert_eq!(hash.len(), 16);
    assert_eq!(
        first["url"],
        format!("https://{}.localhost/_drafts/{slug}/{hash}", site.slug)
    );
    assert_eq!(
        preview().await["hash"],
        hash.as_str(),
        "the same draft gives the same link"
    );

    let changed = HOME.replace("Fresh bread", "Warm bread");
    let update = json!({ "site": site.slug, "path": "/", "html": changed });
    call(&app, &token, "update_page", update).await.assert_ok();
    assert_ne!(preview().await["hash"], hash.as_str());

    let page = Page::query().first().await?.expect("a page");
    assert_eq!(page.live_version_id, None);
    assert_eq!(page.releases().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_publish_that_breaks_the_rules_lists_the_errors(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Owner).await?;
    call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/", "html": HOME }),
    )
    .await
    .assert_ok();
    // A draft saved before a rule it now breaks, which publish checks again.
    Page::query()
        .filter(Page::site_id.eq(site.id))
        .update()
        .draft_html(HOME.replace("<title>Harbour Bakery</title>", ""))
        .await?;

    call(&app, &token, "publish_page", json!({ "site": site.slug, "path": "/" }))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .assert_json_path(
            "result.content.0.text",
            "The page wasn't published. Fix these errors in the draft with update_page, then publish again:\nLine 1: The page needs one non-empty <title>. (page-title)",
        );

    Ok(())
}

#[laravel::test]
async fn a_page_cant_publish_an_image_the_library_doesnt_hold(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;
    let html = HOME.replace(
        "<h1>Fresh bread</h1>",
        r#"<h1>Fresh bread</h1><img src="/assets/0123456789abcdef.webp" alt="A loaf">"#,
    );
    let page = json!({ "site": site.slug, "path": "/" });
    call(
        &app,
        &token,
        "create_page",
        json!({ "site": site.slug, "path": "/", "html": html }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", false);

    for tool in ["publish_page", "preview_page"] {
        assert!(
            refusal(call(&app, &token, tool, page.clone()))
                .await
                .contains("/assets/0123456789abcdef.webp isn't in the site's media library."),
            "{tool}"
        );
    }

    create!(Media::factory() { site: &site, hash: "0123456789abcdef", extension: "webp" }).await?;
    answer(call(&app, &token, "publish_page", page)).await;

    Ok(())
}

#[laravel::test]
async fn an_owner_can_launch_a_site_and_take_it_back(app: Application) -> laravel::Result<()> {
    let (_, site, token) = member(Role::Owner).await?;

    call(
        &app,
        &token,
        "launch_site",
        json!({ "site": site.slug, "launched": true }),
    )
    .await
    .assert_ok()
    .assert_json_path(
        "result.structuredContent",
        json!({ "launched": true, "url": format!("https://{}.localhost", site.slug) }),
    );
    let launched = Site::find_or_fail(site.id).await?;
    assert!(launched.launched_at.is_some());
    assert_eq!(launched.revision, 1);

    call(
        &app,
        &token,
        "launch_site",
        json!({ "site": site.slug, "launched": false }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.launched", false);
    let back = Site::find_or_fail(site.id).await?;
    assert!(back.launched_at.is_none());
    assert_eq!(back.revision, 2);

    Ok(())
}

#[laravel::test]
async fn an_editor_cannot_launch_a_site(app: Application) -> laravel::Result<()> {
    let (_, site, token) = member(Role::Editor).await?;

    call(
        &app,
        &token,
        "launch_site",
        json!({ "site": site.slug, "launched": true }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.isError", true)
    .assert_json_path("result.content.0.text", "Only the site's owners can launch it.");
    assert!(Site::find_or_fail(site.id).await?.launched_at.is_none());

    Ok(())
}

/// The `structuredContent` of a tool call that succeeded.
async fn answer(request: TestRequest) -> Value {
    let mut body = request
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .json();
    body["result"]["structuredContent"].take()
}

/// The text of a tool result that failed.
async fn refusal(request: TestRequest) -> String {
    let body = request
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .json();
    body["result"]["content"][0]["text"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[laravel::test]
async fn an_owner_renames_a_site(app: Application) -> laravel::Result<()> {
    let (_, site, token) = member(Role::Owner).await?;

    call(
        &app,
        &token,
        "rename_site",
        json!({ "site": site.slug, "name": " Harbour Bread " }),
    )
    .await
    .assert_ok()
    .assert_json_path(
        "result.structuredContent",
        json!({ "name": "Harbour Bread", "slug": site.slug, "role": "owner" }),
    );
    assert_eq!(Site::find_or_fail(site.id).await?.name, "Harbour Bread");
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "rename_site",
            json!({ "site": site.slug, "name": "" })
        ))
        .await,
        "A site needs a name of 1 to 255 characters."
    );

    Ok(())
}

#[laravel::test]
async fn an_owner_manages_the_sites_members(app: Application) -> laravel::Result<()> {
    let (owner, site, token) = member(Role::Owner).await?;
    let ada = create!(User::factory() { name: "Ada", email: "ada@example.com" }).await?;

    call(
        &app,
        &token,
        "add_member",
        json!({ "site": site.slug, "email": " ADA@example.com " }),
    )
    .await
    .assert_ok()
    .assert_json_path(
        "result.structuredContent",
        json!({ "name": "Ada", "email": "ada@example.com", "role": "editor" }),
    );
    call(&app, &token, "list_members", json!({ "site": site.slug }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent.members",
            json!([
                { "name": "Ada", "email": "ada@example.com", "role": "editor" },
                { "name": owner.name, "email": owner.email, "role": "owner" },
            ]),
        );

    call(
        &app,
        &token,
        "change_member_role",
        json!({ "site": site.slug, "email": "ada@example.com", "role": "owner" }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.role", "owner");
    assert_eq!(site.role_of(&ada).await?, Some(Role::Owner));

    call(
        &app,
        &token,
        "remove_member",
        json!({ "site": site.slug, "email": "ada@example.com" }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.removed", true);
    assert_eq!(site.role_of(&ada).await?, None);

    Ok(())
}

#[laravel::test]
async fn member_changes_are_refused_with_a_reason(app: Application) -> laravel::Result<()> {
    let (owner, site, token) = member(Role::Owner).await?;
    let member_tool = |tool: &str, email: &str| call(&app, &token, tool, json!({ "site": site.slug, "email": email }));

    assert_eq!(
        refusal(member_tool("add_member", "nobody@example.com")).await,
        "There's no account for that email. Ask them to sign up first, then add them."
    );
    assert_eq!(
        refusal(member_tool("add_member", &owner.email)).await,
        "They're already a member of the site."
    );
    assert_eq!(
        refusal(member_tool("remove_member", "nobody@example.com")).await,
        "They aren't a member of the site."
    );
    assert_eq!(
        refusal(member_tool("remove_member", &owner.email)).await,
        "A site needs an owner. Make someone else an owner first."
    );

    Ok(())
}

#[laravel::test]
async fn an_editor_works_on_pages_but_not_settings(app: Application) -> laravel::Result<()> {
    let (_, site, token) = member(Role::Editor).await?;
    let other = User::factory().create().await?;

    call(&app, &token, "list_members", json!({ "site": site.slug }))
        .await
        .assert_ok()
        .assert_json_path("result.isError", false);
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "rename_site",
            json!({ "site": site.slug, "name": "Mine" })
        ))
        .await,
        "Only the site's owners can rename it."
    );
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "add_member",
            json!({ "site": site.slug, "email": other.email })
        ))
        .await,
        "Only the site's owners can add people."
    );
    assert_eq!(
        refusal(call(
            &app,
            &token,
            "remove_member",
            json!({ "site": site.slug, "email": other.email })
        ))
        .await,
        "Only the site's owners can remove people."
    );
    assert_eq!(site.role_of(&other).await?, None);

    Ok(())
}

#[laravel::test]
async fn owner_tools_hide_a_site_the_caller_isnt_on(app: Application) -> laravel::Result<()> {
    let (_, _, token) = member(Role::Owner).await?;
    let elsewhere = Site::factory().create().await?;
    let no_site = format!(
        r#"You have no site "{}". list_sites gives the ones you can work on."#,
        elsewhere.slug
    );

    for (tool, arguments) in [
        ("rename_site", json!({ "site": elsewhere.slug, "name": "Mine" })),
        ("list_members", json!({ "site": elsewhere.slug })),
        (
            "add_member",
            json!({ "site": elsewhere.slug, "email": "a@example.com" }),
        ),
        ("update_theme", json!({ "site": elsewhere.slug, "css": "" })),
    ] {
        assert_eq!(refusal(call(&app, &token, tool, arguments)).await, no_site, "{tool}");
    }

    Ok(())
}

/// A page for the scenario, built from the scenario theme's `btn` class.
fn bakery_page(title: &str, heading: &str) -> String {
    format!(
        r#"<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title}</title>
<meta name="description" content="{title} at Test Bakery.">
</head>
<body>
<main><h1>{heading}</h1><a class="btn" href="/">Home</a></main>
</body>
</html>"#
    )
}

/// The refusals an assistant reads during the scenario, in order, for the snapshot.
#[derive(Default)]
struct Refusals(Vec<String>);

impl Refusals {
    /// Checks that `request` is refused (a tool error in a 200 response) and records why.
    async fn expect(&mut self, label: &str, request: TestRequest) -> String {
        let text = refusal(request).await;
        self.0.push(format!("{label}:\n{text}\n"));
        text
    }
}

/// The manual MCP pass from #72 as one story: owner A sets up a site, then works through
/// members with B, B tries the site as an editor and as a stranger, and the site keeps an
/// owner throughout. Every refusal either of them reads is in the snapshot.
#[laravel::test]
async fn an_owner_and_an_editor_work_through_the_access_rules(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let a = create!(User::factory() { name: "Avery", email: "avery@example.com" }).await?;
    let b = create!(User::factory() { name: "Blake", email: "blake@example.com" }).await?;
    let (_, token_a) = AccessToken::issue(&a, "Claude Code").await?;
    let (_, token_b) = AccessToken::issue(&b, "Claude Code").await?;
    let slug = "test-bread";
    // Calls a tool on the scenario's site as A or as B.
    let on_site = |token: &str, tool: &str, mut arguments: Value| {
        arguments["site"] = json!(slug);
        call(&app, token, tool, arguments)
    };
    let as_a = |tool: &str, arguments: Value| on_site(&token_a, tool, arguments);
    let as_b = |tool: &str, arguments: Value| on_site(&token_b, tool, arguments);
    let email = |email: &str| json!({ "email": email });
    let role = |email: &str, role: &str| json!({ "email": email, "role": role });
    let mut refused = Refusals::default();

    // 1. A creates a site, sets its theme, writes and checks two pages, publishes them and
    // reads the history.
    assert_eq!(
        answer(call(&app, &token_a, "create_site", json!({ "name": "Test Bread" }))).await,
        json!({ "name": "Test Bread", "slug": slug, "role": "owner" })
    );
    answer(as_a("update_theme", json!({ "css": THEME }))).await;
    let home = bakery_page("Test Bakery", "Fresh bread");
    let about = bakery_page("About Test Bakery", "About us");
    assert_eq!(
        answer(as_a("check_page", json!({ "html": home }))).await,
        json!({ "errors": [], "warnings": [] })
    );
    for (path, html) in [("/", &home), ("/about", &about)] {
        answer(as_a("create_page", json!({ "path": path, "html": html }))).await;
        answer(as_a("publish_page", json!({ "path": path }))).await;
    }
    let history = answer(as_a("get_page_history", json!({ "path": "/about" }))).await;
    assert_eq!(history["releases"].as_array().map(Vec::len), Some(1));

    // 2. A page that breaks two rules at once is refused with both, then saved once fixed. (Two
    // h1s is a structure rule the pipeline Worker checks, and the fake here passes it.)
    let broken = about
        .replace("<h1>About us</h1>", r#"<h1 onclick="go()">Menu</h1>"#)
        .replace("</main>", "</main><script>alert(1)</script>");
    refused
        .expect(
            "2. A create_page with an inline handler and a script",
            as_a("create_page", json!({ "path": "/menu", "html": broken })),
        )
        .await;
    let menu = json!({ "path": "/menu", "html": bakery_page("Menu", "Menu") });
    answer(as_a("create_page", menu)).await;

    // 3. A renames the site; the slug stays, and an empty or overlong name is refused.
    assert_eq!(
        answer(as_a("rename_site", json!({ "name": "Test Bakery" }))).await,
        json!({ "name": "Test Bakery", "slug": slug, "role": "owner" })
    );
    for (label, name) in [("an empty name", String::new()), ("300 characters", "x".repeat(300))] {
        let request = as_a("rename_site", json!({ "name": name }));
        refused.expect(&format!("3. A rename_site to {label}"), request).await;
    }

    // 4. A manages members: B joins as an editor, can't join twice, and A can't leave the site
    // without an owner.
    refused
        .expect(
            "4. A add_member with an email that has no account",
            as_a("add_member", email("nobody@example.com")),
        )
        .await;
    assert_eq!(
        answer(as_a("add_member", email(&b.email))).await,
        json!({ "name": "Blake", "email": "blake@example.com", "role": "editor" })
    );
    refused
        .expect("4. A add_member B again", as_a("add_member", email(&b.email)))
        .await;
    for to in ["owner", "editor"] {
        assert_eq!(answer(as_a("change_member_role", role(&b.email, to))).await["role"], to);
    }
    for (label, request) in [
        ("remove_member A", as_a("remove_member", email(&a.email))),
        (
            "change_member_role A to editor",
            as_a("change_member_role", role(&a.email, "editor")),
        ),
    ] {
        refused.expect(&format!("4. A (the only owner) {label}"), request).await;
    }

    // 5. B works on pages as an editor, but every setting is owner-only.
    assert_eq!(
        answer(call(&app, &token_b, "list_sites", json!({}))).await,
        json!({ "sites": [{ "name": "Test Bakery", "slug": slug, "role": "editor" }] })
    );
    answer(as_b("get_theme", json!({}))).await;
    let edited = about.replace("About us", "About our bakers");
    answer(as_b("update_page", json!({ "path": "/about", "html": edited }))).await;
    answer(as_b("publish_page", json!({ "path": "/about" }))).await;
    let rolled_back = answer(as_b("rollback_page", json!({ "path": "/about" }))).await;
    assert_eq!(rolled_back["version"], history["releases"][0]["version"]);
    for (tool, arguments) in [
        ("update_theme", json!({ "css": "" })),
        ("launch_site", json!({ "launched": true })),
        ("rename_site", json!({ "name": "Blake's Bread" })),
        ("add_member", email("nobody@example.com")),
        ("change_member_role", role(&a.email, "editor")),
        ("remove_member", email(&a.email)),
    ] {
        refused
            .expect(&format!("5. B (editor) {tool}"), as_b(tool, arguments))
            .await;
    }

    // 6. Once removed, B can't tell the site from one that doesn't exist.
    assert_eq!(
        answer(as_a("remove_member", email(&b.email))).await,
        json!({ "removed": true })
    );
    assert_eq!(
        answer(call(&app, &token_b, "list_sites", json!({}))).await,
        json!({ "sites": [] })
    );
    let on_the_site = refused
        .expect("6. B (not a member) list_pages", as_b("list_pages", json!({})))
        .await;
    let nowhere = refused
        .expect(
            "6. B list_pages on a site that doesn't exist",
            call(&app, &token_b, "list_pages", json!({ "site": "no-such-site" })),
        )
        .await;
    assert_eq!(on_the_site.replace(slug, "no-such-site"), nowhere);

    // 7. A hands ownership to B. As an editor A can't remove B, and B, now the only owner, can't
    // leave or step down; B makes A an owner again.
    answer(as_a("add_member", role(&b.email, "owner"))).await;
    answer(as_a("change_member_role", role(&a.email, "editor"))).await;
    for (label, request) in [
        (
            "A (now an editor) remove_member B",
            as_a("remove_member", email(&b.email)),
        ),
        (
            "B (the only owner) remove_member B",
            as_b("remove_member", email(&b.email)),
        ),
        (
            "B (the only owner) change_member_role B to editor",
            as_b("change_member_role", role(&b.email, "editor")),
        ),
    ] {
        refused.expect(&format!("7. {label}"), request).await;
    }
    answer(as_b("change_member_role", role(&a.email, "owner"))).await;
    assert_eq!(
        answer(as_a("list_members", json!({}))).await,
        json!({ "members": [
            { "name": "Avery", "email": "avery@example.com", "role": "owner" },
            { "name": "Blake", "email": "blake@example.com", "role": "owner" },
        ] })
    );

    // 8. A launches the site, then puts the coming-soon page back.
    for launched in [true, false] {
        assert_eq!(
            answer(as_a("launch_site", json!({ "launched": launched }))).await["launched"],
            launched
        );
    }

    insta::assert_snapshot!(refused.0.join("\n"));

    Ok(())
}

const SHARED_HEADER: &str = "<header><a href=\"/\">Harbour Bakery</a></header>";

#[laravel::test]
async fn an_assistant_shares_a_header_between_pages(app: Application) -> laravel::Result<()> {
    let _pipeline = fake_pipeline();
    let (_, site, token) = member(Role::Editor).await?;
    let slug = site.slug.as_str();
    let part = json!({ "site": slug, "name": "header" });
    let page = json!({ "site": slug, "path": "/" });
    let html = HOME.replace("<body>", "<body>\n<site-part name=\"header\"></site-part>");
    assert_ne!(html, HOME);

    call(&app, &token, "check_page", json!({ "site": slug, "html": html }))
        .await
        .assert_ok()
        .assert_json_path(
            "result.structuredContent.errors.0",
            "Line 7: The site has no part named \"header\". Make it with save_part first. (site-part)",
        );
    call(
        &app,
        &token,
        "save_part",
        json!({ "site": slug, "name": "header", "html": SHARED_HEADER }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.live", false)
    .assert_json_path("result.structuredContent.unpublished_changes", true);
    call(
        &app,
        &token,
        "create_page",
        json!({ "site": slug, "path": "/", "html": html }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.structuredContent.path", "/");
    call(&app, &token, "publish_page", page.clone()).await.assert_ok();

    call(&app, &token, "delete_part", part.clone())
        .await
        .assert_ok()
        .assert_json_path(
            "result.content.0.text",
            "The part is still used on /. Take it off those pages, and publish the ones that are live, first.",
        );
    let first = call(&app, &token, "get_part", part.clone()).await;
    first
        .assert_ok()
        .assert_json_path("result.structuredContent.live_on", json!(["/"]))
        .assert_json_path("result.structuredContent.in_drafts_of", json!(["/"]))
        .assert_json_path("result.structuredContent.live_html", Value::Null)
        .assert_json_path("result.structuredContent.unpublished_changes", false);

    let two_headings = "<header><h1>Harbour Bakery</h1><p id=\"x\">Hi</p></header>";
    call(
        &app,
        &token,
        "save_part",
        json!({ "site": slug, "name": "header", "html": two_headings }),
    )
    .await
    .assert_ok();
    call(&app, &token, "preview_page", page)
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.unpublished_parts", json!(["header"]));
    call(&app, &token, "publish_part", part.clone())
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.live_on", json!(["/"]))
        .assert_json_path("result.structuredContent.unpublished_changes", false);
    call(&app, &token, "rollback_part", part)
        .await
        .assert_ok()
        .assert_json_path("result.structuredContent.unpublished_changes", true);

    Ok(())
}

#[laravel::test]
async fn a_strangers_parts_dont_exist(app: Application) -> laravel::Result<()> {
    let (_, site, _) = member(Role::Owner).await?;
    let stranger = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&stranger, "Claude Code").await?;

    for tool in ["get_part", "publish_part", "rollback_part", "delete_part"] {
        call(&app, &token, tool, json!({ "site": site.slug, "name": "header" }))
            .await
            .assert_ok()
            .assert_json_path(
                "result.content.0.text",
                format!(
                    r#"You have no site "{}". list_sites gives the ones you can work on."#,
                    site.slug
                ),
            );
    }

    Ok(())
}
