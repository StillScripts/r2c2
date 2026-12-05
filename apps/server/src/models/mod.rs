mod access_token;
mod audit_log;
mod domain;
mod enquiry;
mod form;
mod membership;
mod page;
mod page_version;
mod release;
mod site;
mod stylesheet;
mod theme;
mod user;

pub use access_token::{AccessToken, AccessTokenFactory, AccessTokenPolicy};
pub use audit_log::{AuditLog, AuditLogFactory};
pub use domain::{Domain, DomainFactory};
pub use enquiry::{Enquiry, EnquiryFactory};
pub use form::{Declaration, Form, FormFactory};
pub use membership::{Membership, Role};
pub use page::{DraftError, MAX_PATH_LENGTH, Page, PageFactory};
pub use page_version::{PageVersion, PageVersionFactory};
pub use release::{Release, ReleaseFactory};
pub use site::{Site, SiteFactory, SiteSummary};
pub use stylesheet::{Stylesheet, StylesheetFactory};
pub use theme::{Theme, ThemeFactory};
pub use user::{User, UserFactory, View};

use laravel::model::{Column, Draft};
use laravel::str::Str;

/// Fills an empty `slug` from `source`. Collisions are left to the unique index (spec 6.14).
fn fill_slug<M>(draft: &mut Draft<M>, slug: Column<M, String>, source: Column<M, String>) {
    if draft.get(slug).is_none()
        && let Some(value) = draft.get(source).map(|text| text.slug())
    {
        draft.set(slug, value);
    }
}
