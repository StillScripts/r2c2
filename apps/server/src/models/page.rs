use std::fmt;

use laravel::db::{self, col};
use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model, update,
};
use laravel::str::Str;
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use crate::html::{CheckedDraft, Pipeline, Problem, check_draft};
use crate::models::{Declaration, Enquiry, Form, PageVersion, Part, Release, Site};

/// A page path is at most this long, as in `packages/core/src/pages.ts`.
pub const MAX_PATH_LENGTH: usize = 200;

/// Why a draft wasn't saved.
#[derive(Debug, PartialEq)]
pub enum DraftError {
    /// The path isn't `/` or kebab-case segments (`Page::parse_path`).
    BadPath,
    /// The page broke the house rules: every problem, warnings included, in line order.
    Problems(Vec<Problem>),
    /// Another page on the site has the path.
    PathTaken,
    /// Another page on the site has moved away from the path but is still served there until
    /// its next release.
    PathStillLive,
}

impl fmt::Display for DraftError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Problems(problems) => Problem::write_errors(f, problems),
            Self::BadPath => f.write_str("the path isn't `/` or lowercase words joined by hyphens."),
            Self::PathTaken => f.write_str("another page on the site already has that path."),
            Self::PathStillLive => {
                f.write_str("another page moved away from that path but is still live there until it's next published.")
            }
        }
    }
}

/// `draft_html` is the working copy; `title` and `description` are copied from it on save.
#[model(hooks)]
pub struct Page {
    pub id: u64,
    pub site_id: u64,
    pub title: String,
    pub description: Option<String>,
    pub slug: String,
    pub path: String,
    pub draft_html: String,
    pub live_version_id: Option<u64>,
    /// Where the live version is served. It differs from `path` after a move, until the next
    /// release.
    pub live_path: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub live_version: BelongsTo<Option<PageVersion>>,
    #[has_many]
    pub versions: HasMany<PageVersion>,
    #[has_many]
    pub releases: HasMany<Release>,
    #[belongs_to_many]
    pub forms: BelongsToMany<Form, Declaration>,
    #[has_many]
    pub enquiries: HasMany<Enquiry>,
}

impl Hooks for Page {
    async fn creating(page: &mut Draft<Self>) -> laravel::Result<()> {
        if page.get(Page::slug).is_none()
            && let (Some(site_id), Some(title)) = (page.get(Page::site_id).copied(), page.get(Page::title).cloned())
        {
            page.set(Page::slug, Self::free_slug(site_id, &title).await?);
        }

        Ok(())
    }
}

impl Page {
    /// Normalises a typed-in path to `/` or lowercase kebab-case segments (`/services/roofing`),
    /// or `None` if it isn't one. Ports `parsePagePath` in `packages/core/src/pages.ts`, except
    /// that percent-encoded characters are refused rather than decoded.
    pub fn parse_path(input: &str) -> Option<String> {
        let segments: Vec<String> = input
            .trim()
            .split('/')
            .filter(|segment| !segment.is_empty())
            .map(str::to_lowercase)
            .collect();
        let path = format!("/{}", segments.join("/"));

        (path.len() <= MAX_PATH_LENGTH && segments.iter().all(|segment| is_kebab_case(segment))).then_some(path)
    }

    /// The page on site `site_id` at `path`, already normalised.
    pub async fn at(site_id: u64, path: &str) -> laravel::Result<Option<Self>> {
        Page::first_where(Page::site_id.eq(site_id) & Page::path.eq(path)).await
    }

    /// Saves a new page at `path` on `site` (spec 8.1), or says why not. Returns the page and
    /// the warnings that didn't block it.
    pub async fn create_draft(
        site: &Site,
        path: &str,
        html: &str,
        pipeline: &impl Pipeline,
    ) -> laravel::Result<Result<(Self, Vec<Problem>), DraftError>> {
        let Some(path) = Self::parse_path(path) else {
            return Ok(Err(DraftError::BadPath));
        };
        let CheckedDraft {
            draft_with_ids,
            outline,
            warnings,
        } = match check_draft(html, &Part::drafts(site.id).await?, &site.draft_css, pipeline).await? {
            Ok(checked) => checked,
            Err(problems) => return Ok(Err(DraftError::Problems(problems))),
        };

        if Self::live_elsewhere(site.id, &path, None).await? {
            return Ok(Err(DraftError::PathStillLive));
        }

        let created = create!(Page {
            site: site,
            title: outline.title,
            description: outline.description,
            path: &path,
            draft_html: draft_with_ids,
        })
        .await;

        Ok(match created {
            Ok(page) => Ok((page, warnings)),
            Err(error) => Err(Self::clash(site.id, Some(&path), error).await?),
        })
    }

    /// Changes the page's draft to `html`, moves it to `path`, or both, in one write (spec 8.1).
    /// `theme_css` is the page's site's theme. Returns the warnings that didn't block it.
    pub async fn save_draft(
        &mut self,
        theme_css: &str,
        html: Option<&str>,
        path: Option<&str>,
        pipeline: &impl Pipeline,
    ) -> laravel::Result<Result<Vec<Problem>, DraftError>> {
        let path = match path.map(Self::parse_path) {
            Some(None) => return Ok(Err(DraftError::BadPath)),
            path => path.flatten(),
        };
        let site_id = self.site_id;
        if let Some(path) = &path
            && Self::live_elsewhere(site_id, path, Some(self.id)).await?
        {
            return Ok(Err(DraftError::PathStillLive));
        }

        let mut warnings = Vec::new();
        let mut update = self.update();
        if let Some(html) = html {
            match check_draft(html, &Part::drafts(site_id).await?, theme_css, pipeline).await? {
                Ok(checked) => {
                    update = update
                        .draft_html(checked.draft_with_ids)
                        .title(checked.outline.title)
                        .description(checked.outline.description);
                    warnings = checked.warnings;
                }
                Err(problems) => return Ok(Err(DraftError::Problems(problems))),
            }
        }
        if let Some(path) = &path {
            update = update.path(path);
        }

        Ok(match update.await {
            Ok(()) => Ok(warnings),
            Err(error) => Err(Self::clash(site_id, path.as_deref(), error).await?),
        })
    }

    /// Whether a page other than `except` is still served at `path`, having moved away from it.
    async fn live_elsewhere(site_id: u64, path: &str, except: Option<u64>) -> laravel::Result<bool> {
        let mut live = Page::site_id.eq(site_id) & Page::live_path.eq(path);
        if let Some(id) = except {
            live &= Page::id.ne(id);
        }
        Page::query().filter(live).exists().await
    }

    /// A failed write that clashed with another page's path. Slugs are numbered when a page is
    /// made, so the path's is the only unique index a draft can hit.
    async fn clash(site_id: u64, path: Option<&str>, error: laravel::Error) -> laravel::Result<DraftError> {
        match path {
            Some(path) if db::is_unique_violation(&error) && Self::at(site_id, path).await?.is_some() => {
                Ok(DraftError::PathTaken)
            }
            _ => Err(error),
        }
    }

    /// The slug for a page titled `title`, numbered (`about-us-2`) when another page on the site
    /// already has it. It names the page in the Loft and never changes, so it can drift from the
    /// title.
    async fn free_slug(site_id: u64, title: &str) -> laravel::Result<String> {
        let mut base = title.slug();
        if base.is_empty() {
            base = "page".into();
        }

        let mut slug = base.clone();
        for number in 2.. {
            let taken = Page::query()
                .filter(Page::site_id.eq(site_id) & Page::slug.eq(&slug))
                .exists()
                .await?;
            if !taken {
                break;
            }
            slug = format!("{base}-{number}");
        }

        Ok(slug)
    }

    /// Where the page is served now: its live path, which lags `path` after a move until the next
    /// release, or its path when it isn't live.
    pub fn served_path(&self) -> &str {
        self.live_path.as_deref().unwrap_or(&self.path)
    }

    /// Puts `version` live at the page's current path, which applies any move since the last
    /// release, or takes the page offline.
    pub async fn set_live_version(&mut self, version: Option<&PageVersion>) -> laravel::Result<()> {
        let path = self.path.clone();
        self.set_live_version_at(version, &path).await
    }

    /// The only place that sets `live_version_id`: refuses a version of another page.
    pub async fn set_live_version_at(&mut self, version: Option<&PageVersion>, path: &str) -> laravel::Result<()> {
        if version.is_some_and(|version| version.page_id != self.id) {
            return Err(laravel::Error::msg("the live version must belong to the page"));
        }

        let live_path = version.map(|_| path.to_owned());
        update!(self {
            live_version_id: version.map(|version| version.id),
            live_path: live_path,
        })
        .await
    }
}

/// A page without its HTML, as the Loft and `list_pages` list it.
#[derive(Serialize, JsonSchema)]
pub struct PageSummary {
    /// Names the page in the Loft's address for it. It never changes.
    pub slug: String,
    pub path: String,
    pub title: String,
    /// Whether a version of the page is published.
    pub live: bool,
    /// Where the published version is served: `path` until the page moves, then its old path
    /// until it's next published.
    pub live_path: Option<String>,
    /// When the draft last changed.
    #[schemars(with = "String")]
    pub updated_at: Timestamp,
}

impl From<&Page> for PageSummary {
    fn from(page: &Page) -> Self {
        Self {
            slug: page.slug.clone(),
            path: page.path.clone(),
            title: page.title.clone(),
            live: page.live_version_id.is_some(),
            live_path: page.live_path.clone(),
            updated_at: page.updated_at,
        }
    }
}

impl PageSummary {
    /// Every page on `site`, by path. Reads only the columns it needs, leaving out the drafts.
    pub async fn all_for(site: &Site) -> laravel::Result<Vec<Self>> {
        #[derive(db::FromRow)]
        struct Row {
            slug: String,
            path: String,
            title: String,
            live_version_id: Option<u64>,
            live_path: Option<String>,
            updated_at: Timestamp,
        }

        let rows: Vec<Row> = db::table("pages")
            .select(["slug", "path", "title", "live_version_id", "live_path", "updated_at"])
            .filter(col("site_id").eq(site.id))
            .order_by("path")
            .get()
            .await?;

        Ok(rows
            .into_iter()
            .map(|row| Self {
                slug: row.slug,
                path: row.path,
                title: row.title,
                live: row.live_version_id.is_some(),
                live_path: row.live_path,
                updated_at: row.updated_at,
            })
            .collect())
    }
}

/// Lowercase letters and digits, in words joined by single hyphens: a slug as `Str::slug` makes one.
fn is_kebab_case(segment: &str) -> bool {
    segment.is_ascii() && segment.slug() == segment
}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Page> {
        let slug = fake.unique().slug();
        let title = slug.headline();

        create!(Page {
            site: Site::factory(),
            title: title.clone(),
            path: format!("/{slug}"),
            draft_html: format!("<!doctype html><html><head><title>{title}</title></head><body></body></html>"),
        })
    }
}
