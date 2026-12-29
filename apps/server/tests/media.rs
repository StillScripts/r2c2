mod common;

use app::config::EDGE_DISK;
use app::media;
use app::models::{
    AccessToken, Media, MediaUpload, Membership, Page, PageVersion, Role, Site, Stylesheet, Theme, User,
};
use laravel::http::client::{self, Attachment};
use laravel::model::{create, joined};
use laravel::storage;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use common::call;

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

#[laravel::test]
async fn an_owner_deletes_an_unused_image_in_the_loft(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Owner).await?;
    let image = create!(Media::factory() { site: &site }).await?;
    let kept = create!(Media::factory() { site: &site }).await?;
    storage::disk(EDGE_DISK)?.put(&image.key(), png(10, 10)).await?;
    let file = format!("{}.{}", image.hash, image.extension);

    app.delete(format!("/sites/{}/media/{file}", site.slug))
        .acting_as(&user)
        .from(&format!("/sites/{}", site.slug))
        .await
        .assert_redirect_to(format!("/sites/{}", site.slug));

    assert!(Media::find(image.id).await?.is_none());
    assert!(Media::find(kept.id).await?.is_some());
    disk.assert_missing(&image.key()).await;

    app.delete(format!("/sites/{}/media/{file}", site.slug))
        .acting_as(&user)
        .from(&format!("/sites/{}", site.slug))
        .await
        .assert_redirect_back_with_errors(&["media"]);

    Ok(())
}

#[laravel::test]
async fn only_owners_delete_images(app: Application) -> laravel::Result<()> {
    let _disk = storage::fake(EDGE_DISK)?;
    let (editor, site) = member(Role::Editor).await?;
    let stranger = User::factory().create().await?;
    let image = create!(Media::factory() { site: &site }).await?;
    let path = format!("/sites/{}/media/{}.{}", site.slug, image.hash, image.extension);

    app.delete(&path).acting_as(&editor).await.assert_forbidden();
    app.delete(&path).acting_as(&stranger).await.assert_not_found();

    let (_, token) = AccessToken::issue(&editor, "Claude Code").await?;
    let delete = json!({ "site": site.slug, "url": image.url() });
    assert_eq!(
        refusal(call(&app, &token, "delete_media", delete)).await,
        "Only the site's owners can delete images."
    );
    assert!(Media::find(image.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn an_image_anything_could_still_show_isnt_deleted(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Owner).await?;
    let (_, token) = AccessToken::issue(&user, "Claude Code").await?;
    let delete = |url: String| call(&app, &token, "delete_media", json!({ "site": site.slug, "url": url }));
    let page_using = |url: &str| format!("<!doctype html><html><body><img src=\"{url}\" alt=\"A\"></body></html>");

    let in_draft = create!(Media::factory() { site: &site }).await?;
    create!(Page::factory() { site: &site, path: "/about", draft_html: page_using(&in_draft.url()) }).await?;

    let in_history = create!(Media::factory() { site: &site }).await?;
    let page = create!(Page::factory() { site: &site, path: "/" }).await?;
    let theme = create!(Theme::factory() { site: &site }).await?;
    let stylesheet = Stylesheet::factory().for_theme(&theme).create().await?;
    create!(PageVersion::factory().for_page(&page, &stylesheet) { html: page_using(&in_history.url()) }).await?;

    let in_css = create!(Media::factory() { site: &site }).await?;
    let styled = create!(Page::factory() { site: &site, path: "/styled" }).await?;
    let css = format!(".hero {{ background: url(\"{}\"); }}", in_css.url());
    let stylesheet = create!(Stylesheet::factory().for_theme(&theme) { css: css }).await?;
    PageVersion::factory().for_page(&styled, &stylesheet).create().await?;

    let in_theme = create!(Media::factory() { site: &site }).await?;
    create!(Theme::factory() { site: &site, css: format!("body {{ background: url({}); }}", in_theme.url()) }).await?;

    for (image, user) in [
        (&in_draft, "/about"),
        (&in_history, "/"),
        (&in_css, "/styled"),
        (&in_theme, "the theme"),
    ] {
        storage::disk(EDGE_DISK)?.put(&image.key(), png(10, 10)).await?;
        let refused = refusal(delete(image.url())).await;
        assert!(refused.ends_with(&format!("Used by: {user}.")), "{refused}");
        disk.assert_exists(&image.key()).await;
    }
    assert_eq!(Media::query().count().await?, 4);

    let unused = create!(Media::factory() { site: &site }).await?;
    assert_eq!(answer(delete(unused.url())).await["removed"], true);
    assert!(
        refusal(delete("/assets/0000000000000000.png".into()))
            .await
            .starts_with("There's no such image")
    );

    Ok(())
}

#[laravel::test]
async fn expired_upload_links_are_swept(app: Application) -> laravel::Result<()> {
    let disk = storage::fake(EDGE_DISK)?;
    let (user, site) = member(Role::Editor).await?;
    let (old, _) = media::request_upload(&site, &user, "old.png").await?;
    storage::disk(EDGE_DISK)?.put(&old.key, png(10, 10)).await?;

    app.travel(16.minutes());
    let (fresh, _) = media::request_upload(&site, &user, "fresh.png").await?;
    storage::disk(EDGE_DISK)?.put(&fresh.key, png(10, 10)).await?;

    media::sweep_uploads().await?;

    assert!(MediaUpload::find(old.id).await?.is_none());
    disk.assert_missing(&old.key).await;
    assert!(MediaUpload::find(fresh.id).await?.is_some());
    disk.assert_exists(&fresh.key).await;

    Ok(())
}
