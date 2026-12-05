use laravel::model::{BelongsTo, BelongsToMany, Draft, Faker, HasMany, Hooks, IntoCreate, create, factory, model};
use laravel::str::Str;
use laravel::time::Timestamp;

use crate::models::{Declaration, Enquiry, Form, PageVersion, Release, Site};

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
        if page.get(Page::slug).is_none()
            && let Some(slug) = page.get(Page::title).map(|title| title.slug())
        {
            page.set(Page::slug, slug);
        }

        Ok(())
    }
}

#[factory(Page)]
pub struct PageFactory;

impl PageFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Page> {
        let slug = fake.unique().slug();

        create!(Page {
            site: Site::factory(),
            title: slug.headline(),
            path: format!("/{slug}"),
            draft_html: format!(
                "<!doctype html><html><head><title>{}</title></head><body></body></html>",
                slug.headline()
            ),
        })
    }
}
