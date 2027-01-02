use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::html::{FormDefinition, part_names};
use crate::models::{Page, Stylesheet, Theme, User};

/// A snapshot of a page as served, named by the hash of its release HTML.
#[model]
pub struct PageVersion {
    pub id: u64,
    pub page_id: u64,
    pub theme_id: u64,
    pub stylesheet_id: u64,
    pub user_id: Option<u64>,
    pub html: String,
    /// The draft it was rendered from, to compare with the draft now and for a changed part to
    /// rebuild the page from (ADR-047). Null on versions without parts from before January 2027.
    pub source_html: Option<String>,
    pub hash: String,
    pub title: String,
    pub description: Option<String>,
    pub forms: Json<Vec<FormDefinition>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub page: BelongsTo<Page>,
    #[belongs_to]
    pub theme: BelongsTo<Theme>,
    #[belongs_to]
    pub stylesheet: BelongsTo<Stylesheet>,
    #[belongs_to]
    pub user: BelongsTo<Option<User>>,
}

impl PageVersion {
    /// The draft it was rendered from, if that uses parts.
    pub fn source_with_parts(&self) -> laravel::Result<Option<&str>> {
        Ok(match &self.source_html {
            Some(source) if !part_names(source)?.is_empty() => Some(source),
            _ => None,
        })
    }

    /// What to compare versions by: the draft if it uses parts, otherwise the HTML as served.
    pub fn own_html(&self) -> laravel::Result<&str> {
        Ok(self.source_with_parts()?.unwrap_or(&self.html))
    }
}

#[factory(PageVersion)]
pub struct PageVersionFactory;

impl PageVersionFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<PageVersion> {
        create!(PageVersion {
            page: Page::factory(),
            theme: Theme::factory(),
            stylesheet: Stylesheet::factory(),
            html: "<!doctype html><html><head><title>Home</title></head><body></body></html>",
            hash: fake.unique().alphanumeric(16),
            title: "Home",
            forms: Json(Vec::new()),
        })
    }

    /// A version of `page` served with `stylesheet` and its theme.
    pub fn for_page(self, page: &Page, stylesheet: &Stylesheet) -> Self {
        let (page_id, theme_id, stylesheet_id) = (page.id, stylesheet.theme_id, stylesheet.id);
        self.state(move |version, _| version.page_id(page_id).theme_id(theme_id).stylesheet_id(stylesheet_id))
    }
}
