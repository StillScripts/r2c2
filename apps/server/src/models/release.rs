use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Page, PageVersion, User};

/// One move of a page's live pointer. No version means the page was taken offline.
#[model]
pub struct Release {
    pub id: u64,
    pub page_id: u64,
    pub page_version_id: Option<u64>,
    pub user_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub page: BelongsTo<Page>,
    #[belongs_to]
    pub page_version: BelongsTo<Option<PageVersion>>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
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
