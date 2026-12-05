use std::collections::HashMap;

use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::time::Timestamp;

use crate::models::{Form, Page, Site, User};

#[model]
pub struct Enquiry {
    pub id: u64,
    pub site_id: u64,
    pub form_id: u64,
    pub page_id: Option<u64>,
    pub data: Json<HashMap<String, String>>,
    pub referrer: Option<String>,
    pub utm: Json<HashMap<String, String>>,
    /// Hash of the form name and sorted fields, for dropping duplicates.
    pub fingerprint: String,
    pub handled_at: Option<Timestamp>,
    pub handled_by_id: Option<u64>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub site: BelongsTo<Site>,
    #[belongs_to]
    pub form: BelongsTo<Form>,
    #[belongs_to]
    pub page: BelongsTo<Option<Page>>,
    #[belongs_to]
    pub handled_by: BelongsTo<Option<User>>,
}

#[factory(Enquiry)]
pub struct EnquiryFactory;

impl EnquiryFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Enquiry> {
        create!(Enquiry {
            site: Site::factory(),
            form: Form::factory(),
            data: Json(HashMap::from([("email".to_owned(), fake.email())])),
            utm: Json(HashMap::new()),
            fingerprint: fake.unique().alphanumeric(16),
        })
    }

    /// Submitted through `form`, on the form's own site.
    pub fn for_form(self, form: &Form) -> Self {
        let (site_id, form_id) = (form.site_id, form.id);
        self.state(move |enquiry, _| enquiry.site_id(site_id).form_id(form_id))
    }
}
