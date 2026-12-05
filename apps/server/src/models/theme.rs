use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::Site;

/// An immutable snapshot of a site's `draft_css`, named by its hash.
#[model]
pub struct Theme {
    pub id: u64,
    pub site_id: u64,
    pub css: String,
    pub hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
}

#[factory(Theme)]
pub struct ThemeFactory;

impl ThemeFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Theme> {
        create!(Theme {
            site: Site::factory(),
            css: "@theme { --color-brand: #0b5; }",
            hash: fake.unique().alphanumeric(16),
        })
    }
}
