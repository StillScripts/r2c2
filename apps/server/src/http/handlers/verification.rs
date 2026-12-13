use laravel::auth::{Authenticated, EmailVerification, InvalidVerificationLink, MustVerifyEmail};
use laravel::inertia::{self, props};
use laravel::prelude::*;
use laravel::url::InvalidSignature;

use crate::http::handlers::home;
use crate::mail::send_verification_link;
use crate::models::User;

#[laravel::auth::page(verification_notice)]
pub async fn notice(user: Authenticated<User>) -> Response {
    if user.has_verified_email() {
        return Redirect::intended(home::show, ()).into_response();
    }

    inertia::render("auth/VerifyEmail", props! { email => &user.email }).into_response()
}

pub async fn resend(user: Authenticated<User>, verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    if user.has_verified_email() {
        return Ok(Redirect::intended(home::show, ()));
    }

    send_verification_link(&verification, &user).await?;
    inertia::flash("status", "We've sent you a new link.")?;

    Ok(redirect!(notice))
}

#[laravel::auth::page(verify_email)]
pub async fn verify(verification: EmailVerification<User>) -> laravel::Result<Redirect> {
    match verification.verify().await {
        Ok(_) => Ok(Redirect::intended(home::show, ())),
        Err(error) if error.is::<InvalidSignature>() || error.is::<InvalidVerificationLink>() => {
            inertia::flash(
                "status",
                "That link has expired or isn't yours. Ask for a new one below.",
            )?;
            Ok(redirect!(notice))
        }
        Err(error) => Err(error),
    }
}
