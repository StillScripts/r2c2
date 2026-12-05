use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model, update,
};
use laravel::str::Str;
use laravel::time::Timestamp;

use crate::models::{Declaration, Enquiry, Form, PageVersion, Release, Site, fill_slug};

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
