use app::config::EDGE_DISK;
use app::models::{AccessToken, Media, MediaUpload, Membership, Role, Site, User};
use laravel::http::client::{self, Attachment};
use laravel::model::{create, joined};
use laravel::storage;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

/// The first bytes of a PNG this size: all `media::add` reads to know what it is.
fn png(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    bytes.extend(width.to_be_bytes());
    bytes.extend(height.to_be_bytes());
    bytes.extend([8, 6, 0, 0, 0, 0, 0, 0, 0]);
    bytes
}

async fn member(role: Role) -> laravel::Result<(User, Site)> {
    let user = User::factory().create().await?;
    let site = Site::factory().create().await?;
    user.sites().attach((&site, joined!(Membership { role }))).await?;
    Ok((user, site))
}

fn call(app: &Application, token: &str, tool: &str, arguments: Value) -> TestRequest {
    app.post("/api/mcp")
        .token(token)
        .json(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": { "name": tool, "arguments": arguments },
        }))
        .header("accept", "application/json, text/event-stream")
}

async fn answer(request: TestRequest) -> Value {
    let mut body = request
        .await
        .assert_ok()
        .assert_json_path("result.isError", false)
        .json();
    body["result"]["structuredContent"].take()
}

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
async fn an_editor_uploads_an_image_in_the_loft(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Editor).await?;

    for _ in 0..2 {
        app.post(format!("/sites/{}/media", site.slug))
            .acting_as(&user)
            .attach("file", Attachment::fake_image("harbour.png", 640, 480))
            .await
            .assert_redirect();
    }

    let media = Media::query().get().await?;
    assert_eq!(media.len(), 1, "the same image twice is one entry");
    let image = &media[0];
    assert_eq!((image.site_id, image.user_id), (site.id, Some(user.id)));
    assert_eq!((image.extension.as_str(), image.width, image.height), ("png", 640, 480));
    assert_eq!(image.name, "harbour.png");
    assert_eq!(image.hash.len(), 16);
    disk.assert_exists(&format!("sites/{}/assets/{}.png", site.id, image.hash))
        .await;

    app.get(format!("/sites/{}", site.slug))
        .acting_as(&user)
        .await
        .assert_inertia()
        .component("Site")
        .equals("host", format!("{}.localhost", site.slug))
        .has_count("media", 1)
        .equals("media.0.url", image.url())
        .equals("media.0.width", 640);

    Ok(())
}

#[laravel::test]
async fn the_loft_refuses_what_isnt_an_image_it_serves(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Owner).await?;
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><script>alert(1)</script></svg>"#;

    for file in [
        Attachment::from_data(svg, "logo.svg"),
        Attachment::from_data("not a picture", "photo.png"),
        Attachment::fake("huge.png", 11 * 1024),
    ] {
        app.post(format!("/sites/{}/media", site.slug))
            .acting_as(&user)
            .from(&format!("/sites/{}", site.slug))
            .attach("file", file)
            .await
            .assert_redirect_back_with_errors(&["file"]);
    }
    assert_eq!(Media::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_stranger_cant_upload_to_a_site(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(EDGE_DISK)?;
    let stranger = User::factory().create().await?;
    let site = Site::factory().create().await?;

    app.post(format!("/sites/{}/media", site.slug))
        .acting_as(&stranger)
        .attach("file", Attachment::fake_image("harbour.png", 10, 10))
        .await
        .assert_not_found();
    assert_eq!(Media::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_assistant_uploads_through_a_signed_link(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Editor).await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;
    let upload = json!({ "site": site.slug, "name": "harbour.png" });

    let link = answer(call(&app, &token, "request_upload", upload)).await;
    assert_eq!(link["method"], "PUT");
    assert!(
        link["curl"]
            .as_str()
            .unwrap_or_default()
            .starts_with("curl --fail -X PUT --upload-file FILE")
    );
    let finish = json!({ "site": site.slug, "upload": link["upload"] });

    assert_eq!(
        refusal(call(&app, &token, "finish_upload", finish.clone())).await,
        "Nothing has been uploaded to that link yet. Send the file with the curl command first."
    );

    let staged = MediaUpload::query().first().await?.expect("an upload").key;
    assert!(staged.starts_with(&format!("sites/{}/uploads/", site.id)));
    storage::disk(EDGE_DISK)?.put(&staged, png(1200, 800)).await?;

    let image = answer(call(&app, &token, "finish_upload", finish.clone())).await;
    assert_eq!(image["name"], "harbour.png");
    assert_eq!(
        (image["width"].as_u64(), image["height"].as_u64()),
        (Some(1200), Some(800))
    );
    let url = image["url"].as_str().unwrap_or_default();
    disk.assert_exists(&format!("sites/{}{url}", site.id)).await;
    disk.assert_missing(&staged).await;

    assert!(
        refusal(call(&app, &token, "finish_upload", finish))
            .await
            .starts_with("There's no such upload"),
        "an upload is added once"
    );
    let listed = answer(call(&app, &token, "list_media", json!({ "site": site.slug }))).await;
    assert_eq!(listed["media"][0]["url"], url);

    Ok(())
}

#[laravel::test]
async fn an_upload_link_is_only_its_owners_and_expires(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Editor).await?;
    let other = User::factory().create().await?;
    other
        .sites()
        .attach((&site, joined!(Membership { role: Role::Owner })))
        .await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;
    let (_, other_token) = AccessToken::issue(&other, "Claude Code").await?;

    let link = answer(call(
        &app,
        &token,
        "request_upload",
        json!({ "site": site.slug, "name": "harbour.png" }),
    ))
    .await;
    let staged = MediaUpload::query().first().await?.expect("an upload").key;
    storage::disk(EDGE_DISK)?.put(&staged, png(10, 10)).await?;
    let finish = json!({ "site": site.slug, "upload": link["upload"] });

    assert!(
        refusal(call(&app, &other_token, "finish_upload", finish.clone()))
            .await
            .starts_with("There's no such upload")
    );

    app.travel(16.minutes());
    assert!(
        refusal(call(&app, &token, "finish_upload", finish))
            .await
            .starts_with("There's no such upload")
    );
    assert_eq!(Media::query().count().await?, 0);
    assert_eq!(MediaUpload::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn an_assistant_imports_a_public_image(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(EDGE_DISK)?;
    let http = client::fake()
        .with(
            "93.184.216.34/photos/harbour.png",
            client::response().body(png(300, 200)),
        )
        .with(
            "93.184.216.34/moved",
            client::response().status(301).header("location", "/photos/harbour.png"),
        )
        .prevent_stray_requests();
    let (user, site) = member(Role::Editor).await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;

    let image = answer(call(
        &app,
        &token,
        "import_image",
        json!({ "site": site.slug, "url": "https://93.184.216.34/moved" }),
    ))
    .await;

    assert_eq!(image["name"], "harbour.png");
    assert_eq!(image["width"], 300);
    let media = Media::query().first().await?.expect("an image");
    disk.assert_exists(&media.key()).await;
    http.assert_sent_count(2);

    Ok(())
}

#[laravel::test]
async fn an_import_refuses_private_hosts_and_non_images(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(EDGE_DISK)?;
    let _http = client::fake()
        .with(
            "93.184.216.34/page",
            client::response().body("<!doctype html><p>Hi</p>"),
        )
        .with(
            "93.184.216.34/inward",
            client::response().status(302).header("location", "https://127.0.0.1/"),
        )
        .prevent_stray_requests();
    let (user, site) = member(Role::Editor).await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;
    let import = |url: &str| call(&app, &token, "import_image", json!({ "site": site.slug, "url": url }));

    for (url, reason) in [
        ("http://93.184.216.34/page", "only https URLs can be imported."),
        ("https://127.0.0.1/", "its host is on a private network."),
        ("https://[::1]/", "its host is on a private network."),
        ("https://169.254.169.254/latest", "its host is on a private network."),
        ("https://93.184.216.34/inward", "its host is on a private network."),
    ] {
        assert_eq!(
            refusal(import(url)).await,
            format!("The image couldn't be fetched: {reason}"),
            "{url}"
        );
    }
    assert!(
        refusal(import("https://93.184.216.34/page"))
            .await
            .starts_with("That isn't a WebP")
    );
    assert_eq!(Media::query().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_stranger_cant_see_or_add_media(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(EDGE_DISK)?;
    let stranger = User::factory().create().await?;
    let (_, token) = AccessToken::issue(&stranger, "Claude Code").await?;
    let site = Site::factory().create().await?;
    create!(Media::factory() { site: &site }).await?;

    for (tool, arguments) in [
        ("list_media", json!({ "site": site.slug })),
        ("request_upload", json!({ "site": site.slug, "name": "a.png" })),
        ("finish_upload", json!({ "site": site.slug, "upload": 1 })),
        (
            "import_image",
            json!({ "site": site.slug, "url": "https://93.184.216.34/a.png" }),
        ),
    ] {
        assert!(
            refusal(call(&app, &token, tool, arguments)).await.contains("no site"),
            "{tool}"
        );
    }

    Ok(())
}
