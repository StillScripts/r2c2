use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::validation::{ValidRequest, invalid};

use crate::http::handlers::home;
use crate::models::User;

#[laravel::input]
#[validate(anyone)]
pub struct SignIn {
    #[transform(lowercase)]
    #[validate(required, email)]
    email: String,
    #[validate(required)]
    password: Password,
    #[serde(default)]
    remember: bool,
}

#[laravel::auth::page(login)]
pub async fn create() -> Page {
    inertia::render("auth/SignIn", props! {})
}

pub async fn store(auth: Auth<User>, sign_in: ValidRequest<SignIn>) -> laravel::Result<Redirect> {
    let limit = Limit::per_minute(5);
    let key = format!("sign-in:{}|{}", sign_in.email, sign_in.request().ip());

    if rate_limit::check(&key, limit).await?.is_err() {
        invalid!(email => "Too many tries. Wait a minute, then try again.");
    }

    if let Err(error) = auth
        .attempt(&sign_in.email, &sign_in.password)
        .remember(sign_in.remember)
        .await
    {
        rate_limit::hit(&key, limit).await?;
        return Err(error);
    }

    rate_limit::clear(&key).await?;

    Ok(Redirect::intended(home::show, ()))
}

pub async fn destroy(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;

    inertia.clear_history();

    Ok(redirect!(create))
}
