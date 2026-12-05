use laravel::model::{
    BelongsTo, BelongsToMany, Draft, Faker, HasMany, HasManyThrough, Hooks, IntoCreate, create, factory, model, update,
};
use laravel::time::Timestamp;

use crate::models::{AuditLog, Domain, Enquiry, Form, Membership, Page, Release, Theme, User, fill_slug};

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
        fill_slug(site, Site::slug, Site::name);

        Ok(())
    }
}

impl Site {
    /// The only place that sets `primary_domain_id`: refuses a domain that is unverified or on another site.
    pub async fn set_primary_domain(&mut self, domain: Option<&Domain>) -> laravel::Result<()> {
        if let Some(domain) = domain {
            if domain.site_id != self.id {
                return Err(laravel::Error::msg("the primary domain must belong to the site"));
            }
            if domain.verified_at.is_none() {
                return Err(laravel::Error::msg("the primary domain must be verified"));
            }
        }

        update!(self {
            primary_domain_id: domain.map(|domain| domain.id)
        })
        .await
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
