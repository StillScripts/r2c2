use laravel::auth::{Auth, MustVerifyEmail, Passwords};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::update;
use laravel::prelude::*;
use laravel::time::Timestamp;

use crate::http::handlers::home;
use crate::mail::{ResetYourPassword, first_name, queue_to_member};
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct ForgotPassword {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct NewPassword {
    #[validate(required)]
    token: String,
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required, password)]
    password: Password,
}

#[laravel::query]
pub struct ResetLink {
    #[default]
    email: String,
}

pub async fn create() -> Page {
    inertia::render("auth/ForgotPassword", props! {})
}

/// Sends a reset link. The reply is the same whether or not the email has an account.
pub async fn store(passwords: Passwords<User>, Valid(form): Valid<ForgotPassword>) -> laravel::Result<Redirect> {
    passwords
        .send_reset_link_with(&form.email, async |user, token| {
            let url = route!(edit, token = &token, email = &form.email)?;
            queue_to_member(
                &user,
                ResetYourPassword {
                    name: first_name(&user),
                    url,
                },
            )
            .await
        })
        .await?;
    inertia::flash("status", "If that email has an account, a reset link is on its way.")?;

    Ok(redirect!(create))
}

#[laravel::auth::page(reset_password)]
pub async fn edit(
    passwords: Passwords<User>,
    Params(token): Params<String>,
    Query(ResetLink { email }): Query<ResetLink>,
) -> laravel::Result<Page> {
    let expired = passwords.validate(&email, &token).await?.is_none();

    Ok(inertia::render(
        "auth/ResetPassword",
        props! { token => token, email => email, expired => expired },
    ))
}

/// Saves the new password and signs the member in. Opening the emailed link proves they own the
/// address, so it also counts as verifying it.
pub async fn update(
    passwords: Passwords<User>,
    auth: Auth<User>,
    Valid(form): Valid<NewPassword>,
) -> laravel::Result<Redirect> {
    let mut user = passwords.reset(&form.email, &form.token, &form.password).await?;
    if !user.has_verified_email() {
        update!(user {
            email_verified_at: Some(Timestamp::now())
        })
        .await?;
    }
    auth.login(&user).await?;

    Ok(redirect!(home::show))
}
