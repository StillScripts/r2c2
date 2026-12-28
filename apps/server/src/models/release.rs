use laravel::db::{self, col};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;
use schemars::JsonSchema;
use serde::Serialize;

use crate::models::{Page, PageVersion, PartRelease, User};

/// One move of a page's live pointer. No version means the page was taken offline from `path`.
#[model]
pub struct Release {
    pub id: u64,
    pub page_id: u64,
    pub page_version_id: Option<u64>,
    pub user_id: Option<u64>,
    /// The release of a shared part that rebuilt the page, if that's what caused this one.
    pub part_release_id: Option<u64>,
    /// Where the page was served from this release on, or taken offline from.
    #[default]
    pub path: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub page: BelongsTo<Page>,
    #[belongs_to]
    pub page_version: BelongsTo<Option<PageVersion>>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
    #[belongs_to]
    pub part_release: BelongsTo<Option<PartRelease>>,
}

/// One entry in a page's history, as the Loft and `get_page_history` show it.
#[derive(Serialize, JsonSchema)]
pub struct ReleaseSummary {
    /// When the page went live or offline.
    #[schemars(with = "String")]
    pub at: Timestamp,
    /// Who did it, if their account still exists.
    pub by: Option<String>,
    /// Where the page was served from then on, or taken offline from.
    pub path: String,
    /// The hash of the version put live, which `rollback_page` takes. None when the page went offline.
    pub version: Option<String>,
    /// That version's title.
    pub title: Option<String>,
    /// The shared part whose publish or rollback rebuilt the page, if that's what caused this.
    pub part: Option<String>,
}

impl ReleaseSummary {
    /// `page`'s releases, newest first, without the versions' HTML.
    pub async fn all_for(page: &Page) -> laravel::Result<Vec<Self>> {
        #[derive(db::FromRow)]
        struct Row {
            created_at: Timestamp,
            name: Option<String>,
            path: String,
            hash: Option<String>,
            title: Option<String>,
            part: Option<String>,
        }

        let rows: Vec<Row> = db::table("releases as r")
            .left_join("users as u", col("u.id").eq(col("r.user_id")))
            .left_join("page_versions as v", col("v.id").eq(col("r.page_version_id")))
            .left_join("part_releases as pr", col("pr.id").eq(col("r.part_release_id")))
            .left_join("parts as p", col("p.id").eq(col("pr.part_id")))
            .select([
                "r.created_at",
                "u.name",
                "r.path",
                "v.hash",
                "v.title",
                "p.name as part",
            ])
            .filter(col("r.page_id").eq(page.id))
            .order_by(col("r.id").desc())
            .get()
            .await?;

        Ok(rows
            .into_iter()
            .map(|row| Self {
                at: row.created_at,
                by: row.name,
                path: row.path,
                version: row.hash,
                title: row.title,
                part: row.part,
            })
            .collect())
    }
}

#[factory(Release)]
pub struct ReleaseFactory;

impl ReleaseFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Release> {
        create!(Release { page: Page::factory() })
    }

    /// Puts `version` live on its own page.
    pub fn of(self, version: &PageVersion) -> Self {
        let (page_id, page_version_id) = (version.page_id, version.id);
        self.state(move |release, _| release.page_id(page_id).page_version_id(page_version_id))
    }
}
