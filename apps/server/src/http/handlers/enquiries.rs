use laravel::prelude::*;
use serde_json::{Value, json};

use crate::config::services::Enquiries;
use crate::models::{Enquiry, Intake, MAX_ENQUIRY_BYTES, Receipt};
use crate::signing::{SIGNATURE_HEADER, SITE_HEADER, Signed};

/// `POST /api/enquiries`: the edge's signed, already bot-checked form posts (spec 8.5). The
/// statuses and bodies are the ones `apps/edge/src/forms.ts` reads.
pub async fn store(request: Request) -> laravel::Result<Response> {
    let body: &[u8] = request.content().map(AsRef::as_ref).unwrap_or_default();
    if body.len() > MAX_ENQUIRY_BYTES {
        return Ok(reply(413, None));
    }

    let Some(secret) = laravel::config().section::<Enquiries>().signing_secret.clone() else {
        tracing::error!("R2C2_SIGNING_SECRET isn't set; refusing enquiries");
        return Ok(reply(503, None));
    };
    let site = request.header(SITE_HEADER).unwrap_or_default();
    let signed = Signed {
        site,
        method: request.method().as_str(),
        path: request.path(),
        body,
    };
    let header = request.header(SIGNATURE_HEADER).unwrap_or_default();
    if !signed.verify(&secret, header, laravel::now().timestamp().as_second()) {
        return Ok(reply(401, None));
    }

    let Some(intake) = Intake::parse(body) else {
        return Ok(reply(400, Some(json!({ "body": ["Invalid enquiry."] }))));
    };
    Ok(match Enquiry::receive(site, intake).await? {
        Receipt::Stored(_) | Receipt::Duplicate => reply(201, None),
        Receipt::Invalid(errors) => reply(400, Some(json!(errors))),
        Receipt::UnknownSite => reply(404, None),
        Receipt::RateLimited => reply(429, None),
    })
}

fn reply(status: u16, errors: Option<Value>) -> Response {
    let body = match errors {
        Some(errors) => json!({ "ok": false, "errors": errors }),
        None => json!({ "ok": status == 201 }),
    };
    Json(body).with_status(status).into_response()
}
