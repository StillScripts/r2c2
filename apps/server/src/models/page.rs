use laravel::db;
use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model, update,
};
use laravel::str::Str;
use laravel::time::Timestamp;

use crate::html::{CheckedDraft, NodePipeline, Problem, check_draft};
use crate::models::{Declaration, Enquiry, Form, PageVersion, Release, Site, fill_slug};

/// A page path is at most this long, as in `packages/core/src/pages.ts`.
pub const MAX_PATH_LENGTH: usize = 200;

/// Why a draft wasn't saved.
#[derive(Debug, PartialEq)]
pub enum DraftError {
    /// The page broke the house rules: every problem, warnings included, in line order.
    Problems(Vec<Problem>),
    /// Another page on the site has the path.
    PathTaken,
    /// Another page on the site has the slug its title makes (spec 6.14).
    SlugTaken,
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
        fill_slug(page, Page::slug, Page::title);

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

    /// Saves a new page at `path` on `site` (spec 8.1), or says why not. Returns the page and
    /// the warnings that didn't block it.
    pub async fn create_draft(
        site: &Site,
        path: &str,
        html: &str,
        node: &impl NodePipeline,
    ) -> laravel::Result<Result<(Self, Vec<Problem>), DraftError>> {
        let CheckedDraft {
            draft_with_ids,
            outline,
            warnings,
        } = match check_draft(html, &site.draft_css, node).await? {
            Ok(checked) => checked,
            Err(problems) => return Ok(Err(DraftError::Problems(problems))),
        };

        let created = create!(Page {
            site: site,
            title: outline.title,
            description: outline.description,
            path: path,
            draft_html: draft_with_ids,
        })
        .await;

        Ok(match created {
            Ok(page) => Ok((page, warnings)),
            Err(error) => Err(Self::clash(site.id, path, error).await?),
        })
    }

    /// Changes the page's draft to `html`, moves it to `path`, or both, in one write (spec 8.1).
    /// `site` is the page's site, for its theme. Returns the warnings that didn't block it.
    pub async fn save_draft(
        &mut self,
        site: &Site,
        html: Option<&str>,
        path: Option<&str>,
        node: &impl NodePipeline,
    ) -> laravel::Result<Result<Vec<Problem>, DraftError>> {
        if site.id != self.site_id {
            return Err(laravel::Error::msg("the draft must be checked against the page's site"));
        }

        let mut warnings = Vec::new();
        let mut update = self.update();
        if let Some(html) = html {
            match check_draft(html, &site.draft_css, node).await? {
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
        if let Some(path) = path {
            update = update.path(path);
        }

        Ok(match update.await {
            Ok(()) => Ok(warnings),
            Err(error) => Err(Self::clash(site.id, path.unwrap_or_default(), error).await?),
        })
    }

    /// Which unique index a failed write hit: the path's, or else the slug's.
    async fn clash(site_id: u64, path: &str, error: laravel::Error) -> laravel::Result<DraftError> {
        if !db::is_unique_violation(&error) {
            return Err(error);
        }
        let path_taken = Page::query()
            .filter(Page::site_id.eq(site_id) & Page::path.eq(path))
            .exists()
            .await?;

        Ok(if path_taken {
            DraftError::PathTaken
        } else {
            DraftError::SlugTaken
        })
    }

    /// The only place that sets `live_version_id`: refuses a version of another page.
    pub async fn set_live_version(&mut self, version: Option<&PageVersion>) -> laravel::Result<()> {
        if version.is_some_and(|version| version.page_id != self.id) {
            return Err(laravel::Error::msg("the live version must belong to the page"));
        }

        update!(self {
            live_version_id: version.map(|version| version.id)
        })
        .await
    }
}

/// Lowercase letters and digits, in words joined by single hyphens.
fn is_kebab_case(segment: &str) -> bool {
    segment
        .split('-')
        .all(|word| !word.is_empty() && word.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit()))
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
