use std::collections::{BTreeMap, HashMap};

use laravel::db::{self, Json};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::time::Timestamp;
use serde::Deserialize;
use sha2::{Digest, Sha256};

use crate::html::FormField;
use crate::mail::NewEnquiry;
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

/// The most bytes an enquiry body may have, as `MAX_ENQUIRY_BYTES` in `packages/core`.
pub const MAX_ENQUIRY_BYTES: usize = 32 * 1024;
/// A repeat of the same enquiry within this window is dropped.
const DEDUPE_MINUTES: i64 = 10;

/// Messages for each field that failed, keyed by field name.
pub type FieldErrors = BTreeMap<String, Vec<String>>;

/// What the edge forwards: `EnquiryIntake` in `packages/core/src/enquiry.ts`.
#[derive(Debug, Deserialize)]
pub struct Intake {
    pub form: String,
    pub data: HashMap<String, String>,
    pub source: Option<Source>,
}

/// Where a post came from. Posts without JavaScript have none.
#[derive(Debug, Deserialize)]
pub struct Source {
    pub page: String,
    pub referrer: Option<String>,
    #[serde(default)]
    pub utm: HashMap<String, String>,
}

impl Intake {
    /// The body as JSON, with a form name that's a URL-safe slug; `None` when it isn't one.
    pub fn parse(body: &[u8]) -> Option<Self> {
        let intake: Self = serde_json::from_slice(body).ok()?;
        let slug = !intake.form.is_empty()
            && intake
                .form
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-');
        slug.then_some(intake)
    }
}

/// How intake went.
#[derive(Debug)]
pub enum Receipt {
    /// Stored, with the new enquiry's ID.
    Stored(u64),
    /// The same enquiry came in within the dedupe window, so nothing was stored.
    Duplicate,
    UnknownSite,
    Invalid(FieldErrors),
    RateLimited,
}

impl Enquiry {
    /// Takes an enquiry for `site` (the edge's `x-r2c2-site`), stores it and queues the email to
    /// the site's members (spec 8.5).
    pub async fn receive(site: &str, intake: Intake) -> laravel::Result<Receipt> {
        let site = match site.parse::<u64>() {
            Ok(id) => Site::find(id).await?,
            Err(_) => None,
        };
        let Some(site) = site else {
            return Ok(Receipt::UnknownSite);
        };

        // A form no live page declares is retired, and refused like an unknown one.
        let form = Form::query()
            .filter(Form::site_id.eq(site.id) & Form::name.eq(&intake.form) & Form::pages.exists())
            .first()
            .await?;
        let Some(form) = form else {
            return Ok(Receipt::Invalid(BTreeMap::from([(
                "form".to_owned(),
                vec!["Unknown form.".to_owned()],
            )])));
        };
        let errors = field_errors(&form.fields, &intake.data);
        if !errors.is_empty() {
            return Ok(Receipt::Invalid(errors));
        }

        let mut data = intake.data;
        data.retain(|name, _| form.fields.iter().any(|field| &field.name == name));
        let fingerprint = fingerprint(&form.name, &data);
        let duplicate = Enquiry::query()
            .filter(
                Enquiry::site_id.eq(site.id)
                    & Enquiry::fingerprint.eq(&fingerprint)
                    & Enquiry::created_at.ge(laravel::now().minus(DEDUPE_MINUTES.minutes())),
            )
            .exists()
            .await?;
        if duplicate {
            return Ok(Receipt::Duplicate);
        }

        // 20 a minute with bursts of 40: a bucket of 40 that refills over two minutes.
        let limit = Limit::per(40, 2.minutes());
        if rate_limit::attempt(&format!("enquiries:{}", site.id), limit)
            .await?
            .is_err()
        {
            return Ok(Receipt::RateLimited);
        }

        let source = intake.source;
        let page = match &source {
            Some(source) => {
                Page::query()
                    .filter(Page::site_id.eq(site.id) & Page::live_path.eq(&source.page))
                    .first()
                    .await?
            }
            None => None,
        };
        let (referrer, utm) = source.map(|source| (source.referrer, source.utm)).unwrap_or_default();

        let enquiry = db::transaction(async |_| {
            let enquiry = create!(Enquiry {
                site_id: site.id,
                form_id: form.id,
                page_id: page.as_ref().map(|page| page.id),
                data: Json(data.clone()),
                referrer: referrer.clone(),
                utm: Json(utm.clone()),
                fingerprint: &fingerprint,
            })
            .await?;
            NewEnquiry::queue(&site, &form, &enquiry, page.as_ref()).await?;
            Ok(enquiry)
        })
        .await?;

        Ok(Receipt::Stored(enquiry.id))
    }
}

/// Checks submitted values against the form's fields, as `fieldErrors` in Convex's
/// `enquiries.ts` did. Fields the form doesn't declare are left for the caller to drop.
fn field_errors(fields: &[FormField], data: &HashMap<String, String>) -> FieldErrors {
    let mut errors = FieldErrors::new();
    for field in fields {
        let value = data.get(&field.name).map(|value| value.trim()).unwrap_or_default();
        let mut add = |message: String| errors.entry(field.name.clone()).or_default().push(message);
        if value.is_empty() {
            if field.required {
                add("Required.".to_owned());
            }
            continue;
        }
        let raw = &data[&field.name];
        if let Some(max) = field.max_length
            && raw.encode_utf16().count() > max as usize
        {
            add(format!("Too long (max {max})."));
        }
        if field.kind == "email" && !looks_like_email(value) {
            add("Enter a valid email.".to_owned());
        }
    }
    errors
}

/// `^[^\s@]+@[^\s@]+\.[^\s@]+$`, the check the Loft and Convex use.
fn looks_like_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    let plain = |part: &str| !part.is_empty() && !part.contains(|c: char| c == '@' || c.is_whitespace());
    plain(local)
        && plain(domain)
        && domain
            .char_indices()
            .any(|(at, c)| c == '.' && at > 0 && at + 1 < domain.len())
}

/// The hex SHA-256 of `[form, [[name, value], …]]` with the fields sorted by name.
fn fingerprint(form: &str, data: &HashMap<String, String>) -> String {
    let fields: BTreeMap<&String, &String> = data.iter().collect();
    let fields: Vec<(&String, &String)> = fields.into_iter().collect();
    let json = serde_json::to_string(&(form, fields)).expect("strings always serialise");
    hex::encode(Sha256::digest(json))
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
