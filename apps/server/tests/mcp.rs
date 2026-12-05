use app::models::{AccessToken, Membership, Role, Site, User};
use laravel::model::{create, joined};
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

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
    .assert_json_path("result.serverInfo.name", "loft");

    mcp(
        &app,
        &token,
        json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/list" }),
    )
    .await
    .assert_ok()
    .assert_json_path("result.tools.0.name", "create_site")
    .assert_json_path("result.tools.1.name", "list_sites");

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

    mcp(
        &app,
        &token,
        call_tool_with("create_site", json!({ "name": "  Harbour Bakery " })),
    )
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

    Ok(())
}

#[laravel::test]
async fn create_site_numbers_a_slug_that_is_taken_or_reserved(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;
    create!(Site::factory() { name: "Harbour Bakery" }).await?;

    for (name, slug) in [
        ("Harbour Bakery", "harbour-bakery-2"),
        ("Harbour Bakery", "harbour-bakery-3"),
        ("API", "api-2"),
        ("日本", "site"),
    ] {
        mcp(&app, &token, call_tool_with("create_site", json!({ "name": name })))
            .await
            .assert_ok()
            .assert_json_path("result.structuredContent.slug", slug);
    }

    Ok(())
}

#[laravel::test]
async fn create_site_needs_a_name(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    mcp(&app, &token, call_tool_with("create_site", json!({ "name": "   " })))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true)
        .assert_json_path("result.content.0.text", "The site needs a name.");
    mcp(&app, &token, call_tool("create_site"))
        .await
        .assert_ok()
        .assert_json_path("result.isError", true);

    assert_eq!(Site::query().count().await?, 0);

    Ok(())
}
