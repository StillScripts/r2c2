use laravel::db::Json;
use laravel::model::{BelongsTo, BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::html::FormField;
use crate::models::{Enquiry, Page, Site};

/// The live registry intake checks, refreshed from page outlines on publish.
#[model]
pub struct Form {
    pub id: u64,
    pub site_id: u64,
    pub name: String,
    pub fields: Json<Vec<FormField>>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    /// The live pages that declare this form. None means the form is retired.
    #[belongs_to_many]
    pub pages: BelongsToMany<Page>,
    #[has_many]
    pub enquiries: HasMany<Enquiry>,
}

#[factory(Form)]
pub struct FormFactory;

impl FormFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Form> {
        create!(Form {
            site: Site::factory(),
            name: fake.unique().slug(),
            fields: Json(vec![FormField {
                name: "email".into(),
                kind: "email".into(),
                required: true,
                max_length: None,
            }]),
        })
    }
}
