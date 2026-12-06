use laravel::auth::{Auth, EmailVerification};
use laravel::hash::Password;
use laravel::inertia::{self, Page, props};
use laravel::model::create;
use laravel::prelude::*;

use crate::http::handlers::verification;
use crate::mail::send_verification_link;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignUp {
    #[validate(required, max_length(255))]
    name: String,
    #[transform(lowercase)]
    #[validate(required, email, max_length(255), unique(User::email))]
    email: String,
    #[validate(required, password)]
    password: Password,
}

pub async fn create() -> Page {
    inertia::render("auth/SignUp", props! {})
}

pub async fn store(
    auth: Auth<User>,
    verification: EmailVerification<User>,
    Valid(form): Valid<SignUp>,
) -> laravel::Result<Redirect> {
    let is_admin = !User::query().exists().await?;
    let user = create!(User {
        name: form.name.trim(),
        email: &form.email,
        password: &form.password,
        is_admin,
    })
    .await?;

    auth.login(&user).await?;
    send_verification_link(&verification, &user).await?;

    Ok(redirect!(verification::notice))
}
