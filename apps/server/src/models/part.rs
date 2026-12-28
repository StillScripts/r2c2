use laravel::db::{self, col};
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use crate::html::{CheckedPart, Parts, Pipeline, Problem, check_part, hash_content, is_part_name, part_names};
use crate::models::{Page, PageVersion, Site, User};

/// The longest a part's name may be.
pub const MAX_PART_NAME_LENGTH: usize = 50;

/// Why a part's draft wasn't saved.
#[derive(Debug, PartialEq)]
pub enum PartDraftError {
    BadName,
    /// The part broke its rules: every problem, warnings included, in line order.
    Problems(Vec<Problem>),
}

/// HTML that a site's pages share, such as its header, filled in wherever a page has a
/// `<site-part>` with its name (ADR-047).
#[model]
pub struct Part {
    pub id: u64,
    pub site_id: u64,
    pub name: String,
    pub draft_html: String,
    pub live_version_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub live_version: BelongsTo<Option<PartVersion>>,
    #[has_many]
    pub versions: HasMany<PartVersion>,
    #[has_many]
    pub releases: HasMany<PartRelease>,
}

/// An immutable snapshot of a part's HTML, named by its hash.
#[model]
pub struct PartVersion {
    pub id: u64,
    pub part_id: u64,
    pub user_id: Option<u64>,
    pub html: String,
    pub hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub part: BelongsTo<Part>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

/// One time a part went live, by publish or rollback.
#[model]
pub struct PartRelease {
    pub id: u64,
    pub part_id: u64,
    pub part_version_id: u64,
    pub user_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub part: BelongsTo<Part>,
    #[belongs_to]
    pub part_version: BelongsTo<PartVersion>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl Part {
    /// The part of site `site_id` called `name`.
    pub async fn named(site_id: u64, name: &str) -> laravel::Result<Option<Self>> {
        Part::first_where(Part::site_id.eq(site_id) & Part::name.eq(name)).await
    }

    /// Site `site_id`'s parts by name, with their live versions.
    pub async fn all_with_live(site_id: u64) -> laravel::Result<Vec<Self>> {
        Part::query()
            .filter(Part::site_id.eq(site_id))
            .with(Part::live_version)
            .order_by(Part::name.asc())
            .get()
            .await
    }

    /// The drafts of site `site_id`'s parts, which a page's draft is checked and previewed with.
    pub async fn drafts(site_id: u64) -> laravel::Result<Parts> {
        let parts = Part::query().filter(Part::site_id.eq(site_id)).get().await?;
        Ok(parts.into_iter().map(|part| (part.name, part.draft_html)).collect())
    }

    /// Makes the part called `name` on `site`, or replaces its draft, or says why not. Returns
    /// the part and the warnings that didn't block it.
    pub async fn save_draft(
        site: &Site,
        name: &str,
        html: &str,
        pipeline: &impl Pipeline,
    ) -> laravel::Result<Result<(Self, Vec<Problem>), PartDraftError>> {
        if !is_part_name(name) || name.len() > MAX_PART_NAME_LENGTH {
            return Ok(Err(PartDraftError::BadName));
        }
        let CheckedPart {
            html_with_ids,
            warnings,
        } = match check_part(html, &site.draft_css, pipeline).await? {
            Ok(checked) => checked,
            Err(problems) => return Ok(Err(PartDraftError::Problems(problems))),
        };

        let part = Part::update_or_create(
            Part::site_id.eq(site.id) & Part::name.eq(name),
            create!(Part {
                draft_html: html_with_ids,
                ..
            }),
        )
        .await?;
        Ok(Ok((part, warnings)))
    }

    /// Makes `html` the part's live version, inside the caller's transaction. The live pages that
    /// use the part have to be rebuilt in the same one.
    pub async fn go_live(&mut self, html: &str, user: &User) -> laravel::Result<PartRelease> {
        let version = PartVersion::first_or_create(
            PartVersion::part_id.eq(self.id) & PartVersion::hash.eq(hash_content(html)),
            create!(PartVersion {
                user_id: Some(user.id),
                html: html,
                ..
            }),
        )
        .await?;
        update!(self {
            live_version_id: Some(version.id)
        })
        .await?;
        create!(PartRelease {
            part_id: self.id,
            part_version_id: version.id,
            user_id: Some(user.id),
        })
        .await
    }

    /// The version with `hash`, or else the last one live before the current one.
    pub async fn earlier_version(&self, hash: Option<&str>) -> laravel::Result<Option<PartVersion>> {
        if let Some(hash) = hash {
            return PartVersion::first_where(PartVersion::part_id.eq(self.id) & PartVersion::hash.eq(hash)).await;
        }
        let mut earlier = PartRelease::part_id.eq(self.id);
        if let Some(live) = self.live_version_id {
            earlier &= PartRelease::part_version_id.ne(live);
        }
        let release = PartRelease::query()
            .filter(earlier)
            .order_by(PartRelease::id.desc())
            .first()
            .await?;
        match release {
            Some(release) => PartVersion::find(release.part_version_id).await,
            None => Ok(None),
        }
    }
}

/// Where a site's pages use its parts, read from their HTML.
pub struct PartUse {
    /// The live pages that use any part, with their live versions, by path.
    live: Vec<(Page, Vec<String>)>,
    /// The pages whose drafts use any part, by path.
    drafts: Vec<(Page, Vec<String>)>,
}

impl PartUse {
    pub async fn on(site_id: u64) -> laravel::Result<Self> {
        const TAG: &str = "<site-part";
        let live = Page::query()
            .filter(Page::site_id.eq(site_id) & Page::live_version.exists_where(PageVersion::source_html.is_not_null()))
            .with(Page::live_version)
            .order_by(Page::path.asc())
            .get()
            .await?;
        let drafts = Page::query()
            .filter(Page::site_id.eq(site_id) & Page::draft_html.contains(TAG))
            .order_by(Page::path.asc())
            .get()
            .await?;

        Ok(Self {
            live: live
                .into_iter()
                .map(|page| {
                    let names = part_names(live_source(&page).unwrap_or_default())?;
                    Ok((page, names))
                })
                .collect::<laravel::Result<_>>()?,
            drafts: drafts
                .into_iter()
                .map(|page| {
                    let names = part_names(&page.draft_html)?;
                    Ok((page, names))
                })
                .collect::<laravel::Result<_>>()?,
        })
    }

    /// The live pages that use the part called `name`, with their live versions loaded.
    pub fn live_pages<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Page> {
        using(&self.live, name)
    }

    /// The pages whose drafts use the part called `name`.
    pub fn draft_pages<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a Page> {
        using(&self.drafts, name)
    }
}

fn using<'a>(pages: &'a [(Page, Vec<String>)], name: &'a str) -> impl Iterator<Item = &'a Page> {
    pages
        .iter()
        .filter(move |(_, names)| names.iter().any(|used| used == name))
        .map(|(page, _)| page)
}

/// What `page`'s live version was rendered from, when it uses parts. Needs its live version loaded.
pub fn live_source(page: &Page) -> Option<&str> {
    page.live_version.as_ref()?.source_html.as_deref()
}

/// A part without its HTML, as the Loft and `list_parts` list it.
#[derive(Serialize, JsonSchema)]
pub struct PartSummary {
    pub name: String,
    /// Whether the part has been published.
    pub live: bool,
    /// Whether its draft differs from what's live. Always true before it's first published.
    pub unpublished_changes: bool,
    /// Where each live page that uses it is served.
    pub live_on: Vec<String>,
    /// When the draft last changed.
    #[schemars(with = "String")]
    pub updated_at: Timestamp,
}

impl PartSummary {
    /// `part` with its live version loaded.
    pub fn new(part: &Part, uses: &PartUse) -> Self {
        let live = part.live_version.as_ref();
        Self {
            name: part.name.clone(),
            live: live.is_some(),
            unpublished_changes: live.is_none_or(|version| version.html != part.draft_html),
            live_on: uses
                .live_pages(&part.name)
                .map(|page| page.served_path().to_owned())
                .collect(),
            updated_at: part.updated_at,
        }
    }

    /// Every part of `site`, by name.
    pub async fn all_for(site: &Site) -> laravel::Result<Vec<Self>> {
        let parts = Part::all_with_live(site.id).await?;
        if parts.is_empty() {
            return Ok(vec![]);
        }
        let uses = PartUse::on(site.id).await?;
        Ok(parts.iter().map(|part| Self::new(part, &uses)).collect())
    }
}

/// One time a part went live, as `get_part` lists them.
#[derive(Serialize, JsonSchema)]
pub struct PartReleaseSummary {
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// Who did it, if their account still exists.
    pub by: Option<String>,
    /// The hash of the version put live, which `rollback_part` takes.
    pub version: String,
}

impl PartReleaseSummary {
    /// `part`'s releases, newest first.
    pub async fn all_for(part: &Part) -> laravel::Result<Vec<Self>> {
        #[derive(db::FromRow)]
        struct Row {
            created_at: Timestamp,
            name: Option<String>,
            hash: String,
        }

        let rows: Vec<Row> = db::table("part_releases as r")
            .join("part_versions as v", col("v.id").eq(col("r.part_version_id")))
            .left_join("users as u", col("u.id").eq(col("r.user_id")))
            .select(["r.created_at", "u.name", "v.hash"])
            .filter(col("r.part_id").eq(part.id))
            .order_by(col("r.id").desc())
            .get()
            .await?;

        Ok(rows
            .into_iter()
            .map(|row| Self {
                at: row.created_at,
                by: row.name,
                version: row.hash,
            })
            .collect())
    }
}

#[factory(Part)]
pub struct PartFactory;

impl PartFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Part> {
        create!(Part {
            site: Site::factory(),
            name: fake.unique().slug(),
            draft_html: "<header>Header</header>",
        })
    }
}
