use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, HasManyThrough, Hooks, IntoCreate, create, factory, model,
};
use laravel::str::Str;
use laravel::time::Timestamp;

use crate::models::{AuditLog, Domain, Enquiry, Form, Membership, Page, Release, Theme, User};

#[model(hooks, route_key = "slug")]
pub struct Site {
    pub id: u64,
    pub name: String,
    pub slug: String,
    pub draft_css: String,
    pub primary_domain_id: Option<u64>,
    pub launched_at: Option<Timestamp>,
    #[default]
    pub revision: i64,
    #[default]
    pub synced_revision: i64,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub primary_domain: BelongsTo<Option<Domain>>,
    #[belongs_to_many]
    pub users: BelongsToMany<User, Membership>,
    #[has_many]
    pub domains: HasMany<Domain>,
    #[has_many]
    pub themes: HasMany<Theme>,
    #[has_many]
    pub pages: HasMany<Page>,
    #[has_many_through(Site::pages, Page::releases)]
    pub releases: HasManyThrough<Release>,
    #[has_many]
    pub forms: HasMany<Form>,
    #[has_many]
    pub enquiries: HasMany<Enquiry>,
    #[has_many]
    pub audit_logs: HasMany<AuditLog>,
}

impl Hooks for Site {
    async fn creating(site: &mut Draft<Self>) -> laravel::Result<()> {
        if site.get(Site::slug).is_none()
            && let Some(slug) = site.get(Site::name).map(|name| name.slug())
        {
            site.set(Site::slug, slug);
        }

        Ok(())
    }
}

#[factory(Site)]
pub struct SiteFactory;

impl SiteFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Site> {
        create!(Site {
            name: fake.unique().company(),
            draft_css: "",
        })
    }
}
