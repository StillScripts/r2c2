use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::html::hash_content;
use crate::models::{Site, Theme};

/// The CSS Tailwind compiled for one page from a theme, named by its hash.
#[model]
pub struct Stylesheet {
    pub id: u64,
    pub site_id: u64,
    pub theme_id: u64,
    pub css: String,
    pub hash: String,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub theme: BelongsTo<Theme>,
}

impl Stylesheet {
    /// The site's stored copy of `css`, compiled from `theme`, made the first time a page
    /// publishes with it (spec 8.2). The same CSS from another theme reuses the first row.
    pub async fn snapshot(theme: &Theme, css: &str) -> laravel::Result<Stylesheet> {
        Stylesheet::first_or_create(
            Stylesheet::site_id.eq(theme.site_id) & Stylesheet::hash.eq(hash_content(css)),
            create!(Stylesheet {
                theme_id: theme.id,
                css,
                ..
            }),
        )
        .await
    }
}

#[factory(Stylesheet)]
pub struct StylesheetFactory;

impl StylesheetFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Stylesheet> {
        create!(Stylesheet {
            site: Site::factory(),
            theme: Theme::factory(),
            css: ".text-brand { color: #0b5; }",
            hash: fake.unique().alphanumeric(16),
        })
    }

    /// Compiled from `theme`, on the theme's own site.
    pub fn for_theme(self, theme: &Theme) -> Self {
        let (site_id, theme_id) = (theme.site_id, theme.id);
        self.state(move |stylesheet, _| stylesheet.site_id(site_id).theme_id(theme_id))
    }
}
