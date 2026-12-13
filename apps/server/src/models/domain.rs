use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Site;

#[model]
pub struct Domain {
    pub id: u64,
    pub site_id: u64,
    pub hostname: String,
    pub verified_at: Option<Timestamp>,
    /// Its Cloudflare for SaaS custom hostname: none for a site's address, or without Cloudflare.
    pub cloudflare_id: Option<String>,
    /// Cloudflare's last word on the hostname and its certificate, while it's pending.
    pub status: Option<String>,
    /// Why Cloudflare can't verify it yet, in Cloudflare's words.
    pub problem: Option<String>,
    pub checked_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
}

#[factory(Domain)]
pub struct DomainFactory;

impl DomainFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Domain> {
        create!(Domain {
            site: Site::factory(),
            hostname: format!("{}.example.com", fake.unique().slug()),
            verified_at: laravel::now(),
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|domain, _| domain.verified_at(None::<Timestamp>))
    }
}
