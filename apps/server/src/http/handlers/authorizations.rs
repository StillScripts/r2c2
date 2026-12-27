use laravel::auth::Authenticated;
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::models::{AuthorizationCode, User};
use crate::oauth::{AuthorizationRequest, Refusal};

#[laravel::input]
#[validate(anyone)]
pub struct Decision {
    allow: bool,
}

/// Asks whether an assistant may connect. It always asks, even an assistant that's connected
/// already, because any app on someone's computer can say it's Claude Code.
pub async fn create(request: Request) -> laravel::Result<Response> {
    let asked = match AuthorizationRequest::parse(request.uri().query().unwrap_or_default()) {
        Ok(asked) => asked,
        Err(refusal) => return refuse(refusal),
    };

    // Nothing may show this page in a frame and trick someone into pressing Allow.
    Ok(inertia::render(
        "auth/Authorize",
        props! {
            assistant => asked.client.name,
            destination => asked.destination(),
            local => asked.is_local(),
        },
    )
    .into_response()
    .with_header("x-frame-options", "DENY")
    .with_header("content-security-policy", "frame-ancestors 'none'"))
}

/// Sends the answer back to the assistant. The query is checked again, never trusted from the page.
pub async fn store(user: Authenticated<User>, decision: ValidRequest<Decision>) -> laravel::Result<Response> {
    let asked = match AuthorizationRequest::parse(decision.request().uri().query().unwrap_or_default()) {
        Ok(asked) => asked,
        Err(refusal) => return refuse(refusal),
    };

    let answer = if decision.allow {
        let code = AuthorizationCode::issue(&user, &asked).await?;
        asked.answered(&[("code", &code)])
    } else {
        asked.refused("access_denied", "The person chose not to connect.")
    };
    Ok(inertia::location(answer)?.into_response())
}

fn refuse(refusal: Refusal) -> laravel::Result<Response> {
    match refusal {
        // 403, because it's the one error whose page shows its message.
        Refusal::Untrusted => Err(laravel::abort_with(403, "We don't know this assistant.")),
        Refusal::Redirect(url) => Ok(inertia::location(url)?.into_response()),
    }
}
