use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::html::hash_content;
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

impl Theme {
    /// The site's snapshot of `css`, made the first time a page publishes with it (spec 8.2).
    pub async fn snapshot(site_id: u64, css: &str) -> laravel::Result<Theme> {
        Theme::first_or_create(
            Theme::site_id.eq(site_id) & Theme::hash.eq(hash_content(css)),
            create!(Theme { css, .. }),
        )
        .await
    }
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
