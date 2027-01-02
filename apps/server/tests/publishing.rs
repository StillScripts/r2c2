mod common;

use app::edge::ELEMENTS_HASH;
use app::html::StructureIssue;
use app::jobs::SyncEdge;
use app::models::{DraftError, Form, Page, PageSummary, PageVersion, Release, Site, Stylesheet, Theme, User};
use app::publishing::{PublishError, publish, rollback, unpublish};
use common::html::Replay;
use laravel::model::update;
use laravel::queue;
use laravel::testing::prelude::*;

/// A whole page titled `title`, with `body` in its main.
fn document(title: &str, body: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<title>{title}</title>\n</head>\n<body>\n<main class=\"p-4\"><h1>{title}</h1>{body}</main>\n</body>\n</html>"
    )
}

/// A contact form asking for `fields`, each a labelled text input.
fn contact_form(fields: &[&str]) -> String {
    let inputs: String = fields
        .iter()
        .map(|name| format!("<label>{name} <input name=\"{name}\"></label>"))
        .collect();
    format!("<site-form name=\"contact\"><form>{inputs}<button>Send</button></form></site-form>")
}

fn node() -> Replay {
    Replay {
        css: ".p-4 { padding: 1rem; }".into(),
        ..Replay::default()
    }
}

/// A site, a member to act as, and a saved page at `path`.
async fn site_with_page(path: &str, html: &str) -> laravel::Result<(Site, User, Page)> {
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;
    let page = draft(&site, path, html).await?;
    Ok((site, user, page))
}

async fn draft(site: &Site, path: &str, html: &str) -> laravel::Result<Page> {
    Ok(Page::create_draft(site, path, html, &node()).await?.expect("saved").0)
}

async fn published(site: &Site, page: &mut Page, user: &User) -> laravel::Result<PageVersion> {
    Ok(publish(site, page, user, &node()).await?.expect("published").version)
}

async fn last_release(page: &Page) -> laravel::Result<Release> {
    Ok(Release::query()
        .filter(Release::page_id.eq(page.id))
        .order_by(Release::id.desc())
        .first()
        .await?
        .expect("a release"))
}

async fn revision(site: &Site) -> laravel::Result<i64> {
    Ok(Site::find(site.id).await?.expect("site").revision)
}

#[laravel::test]
async fn publishing_puts_the_draft_live_and_queues_the_edge_sync(_app: Application) -> laravel::Result<()> {
    let queue = queue::fake();
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;

    let version = published(&site, &mut page, &user).await?;

    assert_eq!(page.live_version_id, Some(version.id));
    assert_eq!(page.live_path.as_deref(), Some("/"));
    assert_eq!(version.user_id, Some(user.id));
    assert_eq!(version.title, "Home");
    assert!(version.html.contains(r#"<link rel="stylesheet" href="/assets/"#));
    assert_eq!(page.releases().count().await?, 1);
    assert_eq!(revision(&site).await?, 1);
    queue.assert_pushed_times::<SyncEdge>(1);
    queue.assert_pushed_where::<SyncEdge>(|job| job.site_id == site.id && job.revision == 1);

    Ok(())
}

#[laravel::test]
async fn republishing_identical_html_reuses_the_version_and_appends_a_release(
    _app: Application,
) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;

    let first = published(&site, &mut page, &user).await?;
    let second = published(&site, &mut page, &user).await?;

    assert_eq!(first.id, second.id);
    assert_eq!(page.versions().count().await?, 1);
    assert_eq!(page.releases().count().await?, 2);
    assert_eq!(revision(&site).await?, 2);

    Ok(())
}

#[laravel::test]
async fn a_draft_with_errors_does_not_publish(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;
    let strict = Replay {
        structure: vec![StructureIssue {
            line: 8,
            rule: "heading-level".into(),
            message: "Headings must start at h1".into(),
        }],
        ..node()
    };

    let refused = publish(&site, &mut page, &user, &strict).await?;

    assert!(matches!(refused, Err(PublishError::Problems(problems)) if !problems.is_empty()));
    assert_eq!(page.live_version_id, None);
    assert_eq!(page.releases().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn a_form_page_loads_the_elements_script(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/contact", &document("Contact", &contact_form(&["email"]))).await?;

    let version = published(&site, &mut page, &user).await?;

    let script = version
        .html
        .split(r#"<script type="module" src="/_elements/"#)
        .nth(1)
        .and_then(|rest| rest.split(".js").next())
        .expect("the elements script");
    assert_eq!(script, ELEMENTS_HASH.as_str());
    assert!(version.html.contains("sitekey=\"1x00000000000000000000AA\""));

    Ok(())
}

#[laravel::test]
async fn a_form_with_different_fields_on_another_live_page_fails_and_changes_nothing(
    _app: Application,
) -> laravel::Result<()> {
    let (site, user, mut contact) = site_with_page("/contact", &document("Contact", &contact_form(&["email"]))).await?;
    published(&site, &mut contact, &user).await?;
    let mut footer = draft(&site, "/about", &document("About", &contact_form(&["email", "phone"]))).await?;
    let (themes, stylesheets) = (Theme::query().count().await?, Stylesheet::query().count().await?);

    let refused = publish(&site, &mut footer, &user, &node()).await?;

    assert_eq!(
        refused.err(),
        Some(PublishError::FormClash {
            form: "contact".into(),
            path: "/contact".into(),
        })
    );
    assert_eq!(footer.live_version_id, None);
    assert_eq!(footer.versions().count().await?, 0);
    assert_eq!(footer.releases().count().await?, 0);
    assert_eq!(footer.forms().count().await?, 0);
    let form = Form::first_where(Form::site_id.eq(site.id)).await?.expect("form");
    assert_eq!(form.fields.0.len(), 1);
    assert_eq!(revision(&site).await?, 1);
    assert_eq!(Theme::query().count().await?, themes);
    assert_eq!(Stylesheet::query().count().await?, stylesheets);

    Ok(())
}

#[laravel::test]
async fn the_same_form_on_two_pages_publishes_and_unpublishing_one_keeps_it(_app: Application) -> laravel::Result<()> {
    let form = contact_form(&["email"]);
    let (site, user, mut home) = site_with_page("/", &document("Home", &form)).await?;
    let mut about = draft(&site, "/about", &document("About", &form)).await?;

    published(&site, &mut home, &user).await?;
    published(&site, &mut about, &user).await?;

    let mut contact = Form::first_where(Form::site_id.eq(site.id)).await?.expect("form");
    assert_eq!(Form::query().filter(Form::site_id.eq(site.id)).count().await?, 1);
    assert_eq!(contact.pages().count().await?, 2);

    unpublish(&mut about, &user).await?.expect("unpublished");
    contact.load(Form::pages).await?;
    assert_eq!(contact.pages.iter().map(|page| page.id).collect::<Vec<_>>(), [home.id]);

    unpublish(&mut home, &user).await?.expect("unpublished");
    assert_eq!(contact.pages().count().await?, 0);
    assert!(Form::find(contact.id).await?.is_some());

    Ok(())
}

#[laravel::test]
async fn a_page_that_drops_a_form_leaves_it(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", &contact_form(&["email"]))).await?;
    published(&site, &mut page, &user).await?;

    page.save_draft(&site.draft_css, Some(&document("Home", "")), None, &node())
        .await?
        .expect("saved");
    published(&site, &mut page, &user).await?;

    assert_eq!(page.forms().count().await?, 0);

    Ok(())
}

#[laravel::test]
async fn unpublishing_records_an_offline_release(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;
    published(&site, &mut page, &user).await?;

    unpublish(&mut page, &user).await?.expect("unpublished");

    assert_eq!(page.live_version_id, None);
    assert_eq!(page.live_path, None);
    let last = last_release(&page).await?;
    assert_eq!((last.page_version_id, last.path.as_str()), (None, "/"));
    assert_eq!(revision(&site).await?, 2);
    assert_eq!(unpublish(&mut page, &user).await?, Err(PublishError::NotLive));

    Ok(())
}

#[laravel::test]
async fn rolling_back_puts_the_previous_version_live_again(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;
    let first = published(&site, &mut page, &user).await?;
    page.save_draft(&site.draft_css, Some(&document("Welcome", "")), None, &node())
        .await?
        .expect("saved");
    let second = published(&site, &mut page, &user).await?;

    let back = rollback(&site, &mut page, None, &user, &node())
        .await?
        .expect("rolled back");

    assert_eq!(back.version.id, first.id);
    assert_eq!(page.live_version_id, Some(first.id));
    assert_eq!(page.versions().count().await?, 2);
    assert_eq!(page.releases().count().await?, 3);
    assert_eq!(
        rollback(&site, &mut page, Some(&first.hash), &user, &node())
            .await?
            .err(),
        Some(PublishError::AlreadyLive)
    );

    let forward = rollback(&site, &mut page, Some(&second.hash), &user, &node())
        .await?
        .expect("rolled forward");
    assert_eq!(forward.version.id, second.id);
    assert_eq!(
        rollback(&site, &mut page, Some("nope"), &user, &node()).await?.err(),
        Some(PublishError::NoVersion)
    );

    Ok(())
}

#[laravel::test]
async fn rolling_back_an_offline_page_brings_back_its_last_version(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;
    let version = published(&site, &mut page, &user).await?;
    unpublish(&mut page, &user).await?.expect("unpublished");

    let back = rollback(&site, &mut page, None, &user, &node())
        .await?
        .expect("rolled back");

    assert_eq!(back.version.id, version.id);
    assert_eq!(page.live_path.as_deref(), Some("/"));

    Ok(())
}

#[laravel::test]
async fn rolling_back_into_a_form_clash_is_refused(_app: Application) -> laravel::Result<()> {
    let (site, user, mut about) = site_with_page("/about", &document("About", &contact_form(&["email"]))).await?;
    published(&site, &mut about, &user).await?;
    unpublish(&mut about, &user).await?.expect("unpublished");
    let mut contact = draft(
        &site,
        "/contact",
        &document("Contact", &contact_form(&["email", "phone"])),
    )
    .await?;
    published(&site, &mut contact, &user).await?;

    let refused = rollback(&site, &mut about, None, &user, &node()).await?;

    assert!(matches!(refused, Err(PublishError::FormClash { path, .. }) if path == "/contact"));
    assert_eq!(about.live_version_id, None);

    Ok(())
}

#[laravel::test]
async fn a_move_goes_live_at_the_next_publish(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/about", &document("About", "")).await?;
    published(&site, &mut page, &user).await?;

    page.save_draft(&site.draft_css, None, Some("/about-us"), &node())
        .await?
        .expect("moved");
    assert_eq!(
        (page.path.as_str(), page.live_path.as_deref()),
        ("/about-us", Some("/about"))
    );

    let taken = Page::create_draft(&site, "/about", &document("Other", ""), &node()).await?;
    assert_eq!(taken.err(), Some(DraftError::PathStillLive));

    published(&site, &mut page, &user).await?;
    assert_eq!(page.live_path.as_deref(), Some("/about-us"));
    let last = last_release(&page).await?;
    assert_eq!(last.path, "/about-us");
    draft(&site, "/about", &document("Other", "")).await?;

    Ok(())
}

/// What `list_pages` and `get_page` say about `page`'s unpublished changes, which has to match.
async fn unpublished_changes(site: &Site, page: &Page) -> laravel::Result<Option<bool>> {
    let listed = PageSummary::all_for(site).await?;
    let listed = listed.iter().find(|listed| listed.slug == page.slug).expect("listed");
    let changes = PageSummary::of(page).await?.unpublished_changes;
    assert_eq!(listed.unpublished_changes, changes);
    Ok(changes)
}

#[laravel::test]
async fn a_page_says_whether_its_draft_differs_from_whats_live(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;
    assert_eq!(unpublished_changes(&site, &page).await?, Some(true));
    published(&site, &mut page, &user).await?;
    assert_eq!(unpublished_changes(&site, &page).await?, Some(false));
    let first = page.draft_html.clone();

    let second = first.replace("</h1>", "</h1><p>More</p>");
    page.save_draft("", Some(&second), None, &node()).await?.expect("saved");
    assert_eq!(unpublished_changes(&site, &page).await?, Some(true));
    page.save_draft("", Some(&first), None, &node()).await?.expect("saved");
    assert_eq!(unpublished_changes(&site, &page).await?, Some(false));

    page.save_draft("", None, Some("/home"), &node()).await?.expect("moved");
    assert_eq!(unpublished_changes(&site, &page).await?, Some(true));
    page.save_draft("", Some(&second), None, &node()).await?.expect("saved");
    published(&site, &mut page, &user).await?;
    assert_eq!(unpublished_changes(&site, &page).await?, Some(false));

    rollback(&site, &mut page, None, &user, &node())
        .await?
        .expect("rolled back");
    assert_eq!(unpublished_changes(&site, &page).await?, Some(true));
    unpublish(&mut page, &user).await?.expect("unpublished");
    assert_eq!(unpublished_changes(&site, &page).await?, Some(true));

    Ok(())
}

#[laravel::test]
async fn a_version_published_before_sources_were_kept_doesnt_say(_app: Application) -> laravel::Result<()> {
    let (site, user, mut page) = site_with_page("/", &document("Home", "")).await?;
    let mut version = published(&site, &mut page, &user).await?;
    update!(version {
        source_html: None::<String>
    })
    .await?;
    assert_eq!(unpublished_changes(&site, &page).await?, None);

    let again = published(&site, &mut page, &user).await?;
    assert_eq!(again.id, version.id);
    assert_eq!(unpublished_changes(&site, &page).await?, Some(false));

    Ok(())
}
