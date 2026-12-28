mod common;

use app::edge::elements_key;
use app::jobs::{ForgetHostname, SyncEdge};
use app::models::{Domain, Page, PageVersion, Release, Site, Stylesheet};
use app::publishing::preview;
use common::Fixture;
use common::html::Replay;
use laravel::cache;
use laravel::http::Method;
use laravel::http::client::{self, HttpFake, Request};
use laravel::model::create;
use laravel::queue;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use serde_json::{Value, json};

const R2: &str = "https://r2.test/sites-bucket";
const KV: &str = "https://api.cloudflare.com/client/v4/accounts/account/storage/kv/namespaces/routes";

/// An app whose edge settings point at fakes, so the sync runs.
fn edge_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("R2_ENDPOINT", "https://r2.test"),
            ("R2_BUCKET", "sites-bucket"),
            ("R2_ACCESS_KEY_ID", "key"),
            ("R2_SECRET_ACCESS_KEY", "secret"),
            ("CLOUDFLARE_ACCOUNT_ID", "account"),
            ("CLOUDFLARE_API_TOKEN", "token"),
            ("CLOUDFLARE_KV_NAMESPACE_ID", "routes"),
        ])
        .create()
}

/// R2 and KV that accept everything, and nothing else reachable.
fn cloudflare() -> HttpFake {
    client::fake()
        .with("r2.test/*", 200)
        .with("api.cloudflare.com/*", json!({ "success": true, "errors": [] }))
        .prevent_stray_requests()
}

/// The fixture's site with its address, its page live, and the revision bumped once.
async fn live_site() -> laravel::Result<(Site, Page, PageVersion)> {
    let fixture = Fixture::new().await?;
    let version = fixture.version().await?;
    let Fixture { site, mut page, .. } = fixture;
    page.set_live_version(Some(&version), &page.path.clone()).await?;
    create!(Release::factory() { page_id: page.id, page_version_id: Some(version.id), path: page.path.as_str() })
        .await?;
    site.ensure_address().await?;
    Site::bump_revision(site.id).await?;

    Ok((Site::find_or_fail(site.id).await?, page, version))
}

fn sent(http: &HttpFake) -> Vec<(Method, String)> {
    http.recorded()
        .into_iter()
        .map(|(request, _)| (request.method().clone(), request.url().to_owned()))
        .collect()
}

fn position(sent: &[(Method, String)], method: Method, url: &str) -> usize {
    sent.iter()
        .position(|(m, u)| *m == method && u == url)
        .unwrap_or_else(|| panic!("no {method} {url} in {sent:#?}"))
}

fn kv_writes(http: &HttpFake) -> Value {
    let [(request, _)]: [(Request, _); 1] = http
        .recorded()
        .into_iter()
        .filter(|(request, _)| request.url() == format!("{KV}/bulk"))
        .collect::<Vec<_>>()
        .try_into()
        .expect("one KV write");
    request.data()
}

#[laravel::test(app = edge_app)]
async fn a_sync_writes_files_then_live_copies_then_routes(app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    let (site, page, version) = live_site().await?;
    let version = {
        let html = r#"<!doctype html><html><head><script type="module" src="/_elements/x.js"></script></head></html>"#;
        version.clone().update().html(html).await?;
        PageVersion::find_or_fail(version.id).await?
    };
    let stylesheet = Stylesheet::find_or_fail(version.stylesheet_id).await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_succeeded();

    let sent = sent(&http);
    let id = site.id;
    let html = position(
        &sent,
        Method::PUT,
        &format!("{R2}/sites/{id}/versions/{}.html", version.hash),
    );
    let css = position(
        &sent,
        Method::PUT,
        &format!("{R2}/sites/{id}/assets/{}.css", stylesheet.hash),
    );
    let elements = position(&sent, Method::PUT, &format!("{R2}/{}", elements_key()));
    let live_url = format!("{R2}/sites/{id}{}/index.html", page.path.replace("/", "/live/"));
    let live = position(&sent, Method::PUT, &live_url);
    let routes = position(&sent, Method::PUT, &format!("{KV}/bulk"));
    assert!(html.max(css).max(elements) < live && live < routes, "{sent:#?}");

    http.assert_sent(|request| {
        request.url() == live_url
            && request.has_header("x-amz-meta-page", &page.id.to_string())
            && request.has_header("x-amz-meta-hash", &version.hash)
            && request.has_header("content-type", "text/html; charset=utf-8")
            && request
                .header("authorization")
                .is_some_and(|value| value.starts_with("AWS4-HMAC-SHA256 "))
            && request.body() == version.html.as_bytes()
    });
    assert_eq!(
        kv_writes(&http),
        json!([{
            "key": format!("host:{}.localhost", site.slug),
            "value": json!({ "site": id.to_string(), "status": "coming-soon", "revision": "1" }).to_string(),
        }])
    );
    assert_eq!(Site::find_or_fail(id).await?.synced_revision, 1);

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_sync_deletes_the_copies_a_site_no_longer_serves(app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    let (site, mut page, _) = live_site().await?;
    create!(Release::factory() { page_id: page.id, path: "/old-home" }).await?;
    let gone = create!(Page::factory() { site_id: site.id }).await?;
    create!(Release::factory() { page_id: gone.id, path: gone.path.as_str() }).await?;
    page.update().path("/moved").await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_succeeded();

    let sent = sent(&http);
    let id = site.id;
    position(
        &sent,
        Method::DELETE,
        &format!("{R2}/sites/{id}/live/old-home/index.html"),
    );
    position(
        &sent,
        Method::DELETE,
        &format!("{R2}/sites/{id}/live{}/index.html", gone.path),
    );
    // A move takes effect at the next release, so the page is still served where it was.
    position(
        &sent,
        Method::PUT,
        &format!("{R2}/sites/{id}/live{}/index.html", page.live_path.unwrap()),
    );
    assert!(!sent.iter().any(|(_, url)| url.contains("/moved/")));

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_stale_or_already_synced_job_does_nothing(app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    let (site, _, _) = live_site().await?;
    Site::bump_revision(site.id).await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_succeeded();
    http.assert_nothing_sent();
    assert_eq!(Site::find_or_fail(site.id).await?.synced_revision, 0);

    app.job(SyncEdge {
        site_id: site.id,
        revision: 2,
    })
    .await
    .assert_succeeded();
    assert_eq!(Site::find_or_fail(site.id).await?.synced_revision, 2);
    let count = http.recorded().len();
    app.job(SyncEdge {
        site_id: site.id,
        revision: 2,
    })
    .await
    .assert_succeeded();
    http.assert_sent_count(count);

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn routes_point_every_verified_domain_at_the_primary(app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    // Setting the primary and launching queue syncs of their own; this test runs one by hand.
    let _queue = queue::fake();
    let (mut site, _, _) = live_site().await?;
    let primary = create!(Domain::factory() { site_id: site.id, hostname: "bakery.example" }).await?;
    create!(Domain::factory() { site_id: site.id, hostname: "www.bakery.example" }).await?;
    create!(Domain::factory() { site_id: site.id, hostname: "new.example", verified_at: None::<Timestamp> }).await?;
    site.set_primary_domain(Some(&primary)).await?;
    site.launch(true).await?;
    let site = Site::find_or_fail(site.id).await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: site.revision,
    })
    .await
    .assert_succeeded();

    let mut writes: Vec<(String, Value)> = kv_writes(&http)
        .as_array()
        .expect("entries")
        .iter()
        .map(|entry| {
            let value = serde_json::from_str(entry["value"].as_str().expect("a string")).expect("JSON");
            (entry["key"].as_str().expect("a key").to_owned(), value)
        })
        .collect();
    writes.sort_by(|a, b| a.0.cmp(&b.0));
    let redirect = json!({ "redirect": "https://bakery.example" });
    let mut expected = vec![
        (
            "host:bakery.example".to_owned(),
            json!({ "site": site.id.to_string(), "status": "live", "revision": site.revision.to_string() }),
        ),
        (format!("host:{}.localhost", site.slug), redirect.clone()),
        ("host:www.bakery.example".to_owned(), redirect),
    ];
    expected.sort_by(|a, b| a.0.cmp(&b.0));
    assert_eq!(writes, expected);
    http.assert_sent(|request| {
        request.url() == format!("{KV}/bulk/delete")
            && request.method() == Method::POST
            && request.data() == json!(["host:new.example"])
            && request.has_header("authorization", "Bearer token")
    });

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_failed_write_fails_the_job_and_leaves_the_site_behind(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("r2.test/*", 500)
        .with("api.cloudflare.com/*", json!({ "success": true }))
        .prevent_stray_requests();
    let (site, _, _) = live_site().await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_failed();

    assert_eq!(Site::find_or_fail(site.id).await?.synced_revision, 0);

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_kv_answer_without_success_fails_the_job(app: Application) -> laravel::Result<()> {
    let _http = client::fake()
        .with("r2.test/*", 200)
        .with(
            "api.cloudflare.com/*",
            json!({ "success": false, "errors": [{ "code": 10000 }] }),
        )
        .prevent_stray_requests();
    let (site, _, _) = live_site().await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_failed();

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_sync_already_running_for_the_site_releases_the_job(app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    let (site, _, _) = live_site().await?;
    let lock = cache::lock(&format!("edge-sync:{}", site.id), 10.minutes())?;
    assert!(lock.acquire().await?);

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_released_after(10.seconds());

    http.assert_nothing_sent();

    Ok(())
}

#[laravel::test]
async fn without_edge_settings_a_sync_skips(app: Application) -> laravel::Result<()> {
    let http = client::fake().prevent_stray_requests();
    let (site, _, _) = live_site().await?;

    app.job(SyncEdge {
        site_id: site.id,
        revision: 1,
    })
    .await
    .assert_succeeded();

    http.assert_nothing_sent();
    assert_eq!(Site::find_or_fail(site.id).await?.synced_revision, 0);

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_removed_hostname_loses_its_route(app: Application) -> laravel::Result<()> {
    let http = cloudflare();

    app.job(ForgetHostname {
        site_id: 1,
        hostname: "www.bakery.example".into(),
    })
    .await
    .assert_succeeded();

    http.assert_sent(|request| {
        request.url() == format!("{KV}/bulk/delete") && request.data() == json!(["host:www.bakery.example"])
    });

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn the_command_rebuilds_a_site_now(app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    let (site, _, _) = live_site().await?;
    Domain::query().filter(Domain::site_id.eq(site.id)).delete().await?;

    app.command(&format!("edge:sync {}", site.slug))
        .await
        .assert_successful();

    let site = Site::find_or_fail(site.id).await?;
    assert_eq!((site.revision, site.synced_revision), (2, 2));
    assert!(
        Domain::first_where(Domain::hostname.eq(site.address_hostname()))
            .await?
            .is_some()
    );
    http.assert_sent(|request| request.url() == format!("{KV}/bulk"));

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn the_command_queues_the_sites_that_are_behind(app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (behind, _, _) = live_site().await?;
    let synced = Site::factory().create().await?;

    app.command("edge:sync --behind")
        .await
        .assert_successful()
        .assert_output_contains(&format!("{}: revision 1, synced 0", behind.slug))
        .assert_output_missing(&synced.slug);

    queue.assert_pushed_times::<SyncEdge>(1);
    queue.assert_pushed_where::<SyncEdge>(|job| job.site_id == behind.id && job.revision == 1);

    Ok(())
}

#[laravel::test(app = edge_app)]
async fn a_preview_writes_its_css_then_the_draft_and_nothing_else(_app: Application) -> laravel::Result<()> {
    let http = cloudflare();
    let site = Site::factory().create().await?;
    let pipeline = Replay {
        css: ".p-4 { padding: 1rem; }".into(),
        ..Replay::default()
    };
    let html = "<!doctype html>\n<html lang=\"en\">\n<head>\n<title>Home</title>\n</head>\n<body>\n<main class=\"p-4\"><h1>Home</h1></main>\n</body>\n</html>";
    let (page, _) = Page::create_draft(&site, "/", html, &pipeline).await?.expect("saved");

    let revision = Site::find_or_fail(site.id).await?.revision;

    let preview = preview(&site, &page, &pipeline).await?.expect("previewed");

    let draft = format!("{R2}/sites/{}/drafts/{}/{}.html", site.id, page.slug, preview.hash);
    let sent = sent(&http);
    assert_eq!(sent.len(), 2, "{sent:#?}");
    let html_at = position(&sent, Method::PUT, &draft);
    let css_at = sent
        .iter()
        .position(|(method, url)| *method == Method::PUT && url.starts_with(&format!("{R2}/sites/{}/assets/", site.id)))
        .expect("the CSS");
    assert!(css_at < html_at);
    assert!(
        preview
            .url
            .ends_with(&format!("/_drafts/{}/{}", page.slug, preview.hash))
    );
    assert_eq!(Site::find_or_fail(site.id).await?.revision, revision);
    assert_eq!(PageVersion::query().count().await?, 0);

    Ok(())
}
