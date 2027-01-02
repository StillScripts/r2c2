mod common;

use app::html::{Pipeline, ProblemKind, StructureIssue};
use app::jobs::SyncEdge;
use app::media::{self, MediaError};
use app::models::{Media, Page, PageVersion, Part, PartDraftError, Release, ReleaseSummary, Site, User};
use app::publishing::{
    PartError, PublishError, delete_part, preview, publish, publish_part, rollback, rollback_part, unpublish,
};
use common::html::Replay;
use laravel::model::create;
use laravel::prelude::*;
use laravel::queue;

const HEADER: &str = "<header>\n<a href=\"/\">Home</a>\n<a href=\"/about\">About</a>\n</header>";

fn with_header(title: &str) -> String {
    with_part("header", title)
}

fn with_part(name: &str, title: &str) -> String {
    format!(
        "<!doctype html>\n<html>\n<head>\n<title>{title}</title>\n</head>\n<body>\n<site-part name=\"{name}\"></site-part>\n<main><h1>{title}</h1></main>\n</body>\n</html>"
    )
}

fn contact(fields: &[&str]) -> String {
    let inputs: String = fields
        .iter()
        .map(|name| format!("<label>{name} <input name=\"{name}\"></label>"))
        .collect();
    format!("<footer><site-form name=\"contact\"><form>{inputs}</form></site-form></footer>")
}

fn node() -> Replay {
    Replay::default()
}

struct Bakery {
    site: Site,
    user: User,
}

impl Bakery {
    async fn new() -> laravel::Result<Self> {
        Ok(Self {
            site: Site::factory().create().await?,
            user: User::factory().create().await?,
        })
    }

    async fn part(&self, name: &str, html: &str) -> laravel::Result<Part> {
        Ok(Part::save_draft(&self.site, name, html, &node())
            .await?
            .expect("saved")
            .0)
    }

    async fn draft(&self, path: &str, html: &str) -> laravel::Result<Page> {
        Ok(Page::create_draft(&self.site, path, html, &node())
            .await?
            .expect("saved")
            .0)
    }

    async fn edit(&self, page: &mut Page, html: &str) -> laravel::Result<()> {
        page.save_draft(&self.site.draft_css, Some(html), None, &node())
            .await?
            .expect("saved");
        Ok(())
    }

    async fn publish(&self, page: &mut Page) -> laravel::Result<PageVersion> {
        Ok(publish(&self.site, page, &self.user, &node())
            .await?
            .expect("published")
            .version)
    }

    async fn live(&self, path: &str, html: &str) -> laravel::Result<Page> {
        let mut page = self.draft(path, html).await?;
        self.publish(&mut page).await?;
        Ok(page)
    }

    async fn publish_part(&self, part: &Part) -> laravel::Result<Vec<String>> {
        let published = publish_part(part, &self.user, &node()).await?.expect("published");
        Ok(published.pages.into_iter().map(|(path, _)| path).collect())
    }

    async fn revision(&self) -> laravel::Result<i64> {
        Ok(Site::find_or_fail(self.site.id).await?.revision)
    }
}

async fn served(page: &Page) -> laravel::Result<String> {
    let page = Page::find_or_fail(page.id).await?;
    let version = PageVersion::find_or_fail(page.live_version_id.expect("live")).await?;
    Ok(version.html)
}

#[laravel::test]
async fn a_new_part_goes_live_with_the_first_page_that_uses_it(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    let page = bakery.live("/about", &with_header("About")).await?;

    let html = served(&page).await?;
    assert!(!html.contains("site-part"));
    assert!(html.contains("aria-current=\"page\">About</a>"));
    assert!(html.contains("data-r2c2-id=\"header-"));
    assert!(page.draft_html.contains("<site-part name=\"header\""));

    let part = Part::named(bakery.site.id, "header").await?.expect("a part");
    assert!(part.live_version_id.is_some());
    assert_eq!(part.releases().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn publishing_a_part_rebuilds_the_live_pages_that_use_it(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    let mut home = bakery.live("/", &with_header("Home")).await?;
    let mut about = bakery.live("/about", &with_header("About")).await?;
    let other = bakery
        .live("/other", "<head><title>Other</title></head><h1>Other</h1>")
        .await?;
    let draft = bakery.draft("/draft", &with_header("Draft")).await?;
    let other_html = served(&other).await?;

    bakery.edit(&mut home, &with_header("Unfinished")).await?;
    about
        .save_draft(&bakery.site.draft_css, None, Some("/about-us"), &node())
        .await?
        .expect("moved");
    let part = bakery.part("header", &HEADER.replace(">Home<", ">Start<")).await?;
    assert!(!served(&home).await?.contains("Start"));

    let queue = queue::fake();
    let revision = bakery.revision().await?;
    let pages = bakery.publish_part(&part).await?;

    assert_eq!(pages, ["/", "/about"]);
    queue.assert_pushed_times::<SyncEdge>(1);
    assert_eq!(bakery.revision().await?, revision + 1);
    let html = served(&home).await?;
    assert!(html.contains("Start") && html.contains("<h1"));
    assert!(!html.contains("Unfinished"));
    assert!(served(&about).await?.contains("aria-current=\"page\">About</a>"));
    assert_eq!(served(&other).await?, other_html);

    let about = Page::find_or_fail(about.id).await?;
    assert_eq!(
        (about.path.as_str(), about.live_path.as_deref()),
        ("/about-us", Some("/about"))
    );
    let history = ReleaseSummary::all_for(&about).await?;
    assert_eq!(
        (history[0].part.as_deref(), history[0].path.as_str()),
        (Some("header"), "/about")
    );
    assert_eq!(history[1].part, None);
    assert_eq!(Page::find_or_fail(draft.id).await?.live_version_id, None);

    assert_eq!(
        publish_part(&part, &bakery.user, &node()).await?.err(),
        Some(PartError::AlreadyLive)
    );

    Ok(())
}

#[laravel::test]
async fn one_page_that_cant_be_rebuilt_changes_nothing(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    let home = bakery.live("/", &with_header("Home")).await?;
    let visit = with_header("Visit").replace("<h1>", "<h1 id=\"visit\">");
    bakery.live("/visit", &visit).await?;
    let before = served(&home).await?;
    let revision = bakery.revision().await?;

    let part = bakery
        .part(
            "header",
            &HEADER.replace("<header>\n", "<header>\n<p id=\"visit\">Visit us</p>\n"),
        )
        .await?;
    let refused = publish_part(&part, &bakery.user, &node())
        .await?
        .err()
        .expect("refused");

    let PartError::Pages(pages) = refused else {
        panic!("{refused:?}")
    };
    assert_eq!(pages.len(), 1);
    assert_eq!(pages[0].0, "/visit");
    let PublishError::Problems(problems) = &pages[0].1 else {
        panic!("{pages:?}")
    };
    assert_eq!(problems[0].kind, ProblemKind::SharedId { id: "visit".into() });
    assert_eq!((problems[0].part.as_deref(), problems[0].line), (None, 8));
    assert_eq!(served(&home).await?, before);
    assert_eq!(bakery.revision().await?, revision);
    assert_eq!(part.versions().count().await?, 1);

    Ok(())
}

#[laravel::test]
async fn a_header_moved_into_a_part_word_for_word_still_follows_it(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    let part = bakery.part("header", HEADER).await?;
    let mut page = bakery.live("/", &with_header("Home")).await?;
    let with_parts = page.draft_html.clone();
    let filled = served(&page).await?;

    // The same page written out in full, without the tags publish adds to the head
    let inline = {
        let (head, rest) = filled.split_once("<link rel=\"stylesheet\"").expect("a link");
        let (_, rest) = rest.split_once('>').expect("the link's end");
        format!("{head}{rest}")
    };
    bakery.edit(&mut page, &inline).await?;
    let written = bakery.publish(&mut page).await?;
    assert_eq!(written.source_with_parts()?, None);
    assert_eq!(page.versions().count().await?, 1);
    assert!(
        bakery
            .publish_part(&bakery.part("header", "<header>New</header>").await?)
            .await?
            .is_empty()
    );
    let part = Part::find_or_fail(part.id).await?;
    rollback_part(&part, None, &bakery.user, &node())
        .await?
        .expect("rolled back");

    bakery.edit(&mut page, &with_parts).await?;
    bakery.publish(&mut page).await?;
    assert_eq!(page.versions().count().await?, 1);

    let part = bakery.part("header", "<header>New</header>").await?;
    assert_eq!(bakery.publish_part(&part).await?, ["/"]);
    assert!(served(&page).await?.contains("New</header>"));

    Ok(())
}

#[laravel::test]
async fn a_forms_fields_can_change_in_a_part(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("footer", &contact(&["email"])).await?;
    let home = bakery.live("/", &with_part("footer", "Home")).await?;
    bakery.live("/about", &with_part("footer", "About")).await?;

    let part = bakery.part("footer", &contact(&["email", "phone"])).await?;
    bakery.publish_part(&part).await?;

    let mut home = Page::find_or_fail(home.id).await?;
    home.load(Page::forms).await?;
    assert_eq!(home.forms[0].fields.0.len(), 2);

    let own = format!(
        "<head><title>Own</title></head><h1>Own</h1>{}",
        contact(&["email", "phone"])
    );
    bakery.live("/own", &own).await?;
    let part = bakery.part("footer", &contact(&["email"])).await?;
    let refused = publish_part(&part, &bakery.user, &node()).await?.err();
    let clash = || PublishError::FormClash {
        form: "contact".into(),
        path: "/own".into(),
    };
    assert_eq!(
        refused,
        Some(PartError::Pages(vec![
            ("/".into(), clash()),
            ("/about".into(), clash())
        ]))
    );

    Ok(())
}

/// Publishes a page's draft the first time a page is checked, as if someone else did meanwhile.
struct Interrupted<'a> {
    bakery: &'a Bakery,
    part: Part,
    done: std::sync::atomic::AtomicBool,
}

impl Pipeline for Interrupted<'_> {
    async fn invalid_classes(&self, _theme: &str, _classes: &[String]) -> laravel::Result<Vec<String>> {
        if !self.done.swap(true, std::sync::atomic::Ordering::SeqCst) {
            self.bakery.publish_part(&self.part).await?;
        }
        Ok(vec![])
    }

    async fn compile_css(&self, _theme: &str, _classes: &[String], _css: &str) -> laravel::Result<String> {
        Ok(String::new())
    }

    async fn validate_structure(&self, _html: &str) -> laravel::Result<Vec<StructureIssue>> {
        Ok(vec![])
    }

    async fn theme_problem(&self, _theme: &str) -> laravel::Result<Option<String>> {
        Ok(None)
    }
}

#[laravel::test]
async fn a_page_published_while_a_part_changes_gets_the_new_part(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    bakery.live("/", &with_header("Home")).await?;
    let mut about = bakery.draft("/about", &with_header("About")).await?;
    let part = bakery.part("header", "<header>New</header>").await?;
    let interrupted = Interrupted {
        bakery: &bakery,
        part,
        done: Default::default(),
    };

    publish(&bakery.site, &mut about, &bakery.user, &interrupted)
        .await?
        .expect("published");

    assert!(served(&about).await?.contains("New</header>"));

    Ok(())
}

#[laravel::test]
async fn rolling_back_a_page_keeps_the_live_part(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    let mut page = bakery.live("/", &with_header("First")).await?;
    let first = PageVersion::find_or_fail(page.live_version_id.expect("live")).await?;
    bakery.edit(&mut page, &with_header("Second")).await?;
    bakery.publish(&mut page).await?;
    let part = bakery.part("header", "<header>New</header>").await?;
    bakery.publish_part(&part).await?;
    let mut page = Page::find_or_fail(page.id).await?;

    rollback(&bakery.site, &mut page, None, &bakery.user, &node())
        .await?
        .expect("rolled back");

    let html = served(&page).await?;
    assert!(html.contains("First") && html.contains("New</header>"));
    let already = rollback(&bakery.site, &mut page, Some(&first.hash), &bakery.user, &node()).await?;
    assert_eq!(already.err(), Some(PublishError::AlreadyLive));

    Ok(())
}

#[laravel::test]
async fn rolling_back_a_part_restores_it_everywhere(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    let first = bakery.part("header", HEADER).await?;
    let nothing = rollback_part(&first, None, &bakery.user, &node()).await?;
    assert_eq!(nothing.err(), Some(PartError::NoVersion));
    let home = bakery.live("/", &with_header("Home")).await?;
    let before = served(&home).await?;
    let part = bakery.part("header", "<header>New</header>").await?;
    bakery.publish_part(&part).await?;
    let part = Part::find_or_fail(part.id).await?;

    let back = rollback_part(&part, None, &bakery.user, &node())
        .await?
        .expect("rolled back");

    assert_eq!(served(&home).await?, before);
    assert!(back.part.draft_html.contains("New"));
    let forward = rollback_part(&back.part, None, &bakery.user, &node())
        .await?
        .expect("rolled back");
    assert!(served(&home).await?.contains("New</header>"));
    assert_eq!(forward.pages.len(), 1);
    assert_eq!(part.releases().count().await?, 4);
    assert_eq!(part.versions().count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn a_used_part_cant_be_deleted(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    let part = bakery.part("header", HEADER).await?;
    let mut home = bakery.live("/", &with_header("Home")).await?;
    let inline = "<head><title>Home</title></head><h1>Home</h1>";

    assert_eq!(delete_part(&part).await?, Err(vec!["/".to_owned()]));
    bakery.edit(&mut home, inline).await?;
    assert_eq!(delete_part(&part).await?, Err(vec!["/".to_owned()]));
    bakery.publish(&mut home).await?;
    assert_eq!(delete_part(&part).await?, Ok(()));

    assert_eq!(Part::query().count().await?, 0);
    let rolled = rollback(&bakery.site, &mut home, None, &bakery.user, &node()).await?;
    assert!(
        matches!(rolled.err(), Some(PublishError::Problems(problems)) if matches!(&problems[0].kind, ProblemKind::UnknownPart { part, .. } if part == "header"))
    );
    assert_eq!(Release::query().filter(Release::page_id.eq(home.id)).count().await?, 2);

    Ok(())
}

#[laravel::test]
async fn a_draft_needs_a_name_and_whole_html(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;

    for name in ["", "Main Nav", &"a".repeat(51)] {
        let refused = Part::save_draft(&bakery.site, name, HEADER, &node()).await?;
        assert_eq!(refused.err(), Some(PartDraftError::BadName), "{name}");
    }
    let refused = Part::save_draft(&bakery.site, "header", "<header>\n<div></header>", &node()).await?;
    let Some(PartDraftError::Problems(problems)) = refused.err() else {
        panic!("saved")
    };
    assert_eq!(
        problems[0].to_string(),
        "Line 2: <div> is never closed. In a part, every tag needs its closing tag."
    );

    // A part's headings are only right or wrong on the pages that use it
    let headings = Replay {
        structure: vec![StructureIssue {
            line: 2,
            rule: "heading-level".into(),
            message: "Headings must start at h1".into(),
        }],
        ..node()
    };
    let footer = "<footer><h2>Visit</h2><img src=\"/assets/x.png\"></footer>";
    let refused = Part::save_draft(&bakery.site, "footer", footer, &headings).await?;
    let Some(PartDraftError::Problems(problems)) = refused.err() else {
        panic!("saved")
    };
    assert_eq!(problems.len(), 1);
    assert_eq!(problems[0].to_string(), "Line 1: Images need alt text describing them.");
    Part::save_draft(&bakery.site, "footer", "<footer><h2>Visit</h2></footer>", &headings)
        .await?
        .expect("saved");
    let page = Page::create_draft(&bakery.site, "/", &with_part("footer", "Home"), &headings).await?;
    assert!(page.is_err());

    Ok(())
}

#[laravel::test]
async fn a_preview_names_the_parts_that_arent_live(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    let page = bakery.draft("/", &with_header("Home")).await?;

    let before = preview(&bakery.site, &page, &node()).await?.expect("a preview");
    assert!(before.unpublished_parts.is_empty());
    let mut page = page;
    bakery.publish(&mut page).await?;
    bakery.part("header", "<header>New</header>").await?;
    let after = preview(&bakery.site, &page, &node()).await?.expect("a preview");

    assert_eq!(after.unpublished_parts, ["header"]);
    assert_ne!(after.hash, before.hash);

    Ok(())
}

#[laravel::test]
async fn an_image_a_part_uses_is_kept(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    let image = create!(Media::factory() { site: &bakery.site }).await?;
    let html = format!("<header><img src=\"{}\" alt=\"Logo\"></header>", image.url());
    bakery.part("header", &html).await?;

    let refused = media::delete(&bakery.site, &image.url()).await?;

    assert!(matches!(refused, Err(MediaError::InUse(users)) if users == ["the part header"]));

    Ok(())
}

#[laravel::test]
async fn an_offline_page_is_left_alone(_app: Application) -> laravel::Result<()> {
    let bakery = Bakery::new().await?;
    bakery.part("header", HEADER).await?;
    let mut page = bakery.live("/", &with_header("Home")).await?;
    unpublish(&mut page, &bakery.user).await?.expect("offline");

    let part = bakery.part("header", "<header>New</header>").await?;

    assert!(bakery.publish_part(&part).await?.is_empty());
    assert_eq!(Page::find_or_fail(page.id).await?.live_version_id, None);

    Ok(())
}
