use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Site, User};

/// A settings change: a rename, a domain or a member. Publishing and handling record themselves.
#[model]
pub struct AuditLog {
    pub id: u64,
    pub site_id: u64,
    pub user_id: Option<u64>,
    pub action: String,
    pub subject: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl AuditLog {
    /// Records `action` on `site_id` by `actor`, or by the system (a console command) when `None`.
    pub async fn record(
        site_id: u64,
        actor: Option<&User>,
        action: &str,
        subject: impl Into<String>,
    ) -> laravel::Result<Self> {
        create!(AuditLog {
            site_id: site_id,
            user_id: actor.map(|user| user.id),
            action: action,
            subject: subject.into(),
        })
        .await
    }
}

#[factory(AuditLog)]
pub struct AuditLogFactory;

impl AuditLogFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AuditLog> {
        create!(AuditLog {
            site: Site::factory(),
            action: "domain.added",
            subject: format!("{}.example.com", fake.slug()),
        })
    }
}
