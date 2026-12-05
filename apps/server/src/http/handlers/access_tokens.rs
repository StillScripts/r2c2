use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::{AccessToken, AccessTokenPolicy, User};

#[laravel::input]
#[validate(anyone)]
pub struct NewAccessToken {
    #[validate(required, max_length(100))]
    name: String,
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<NewAccessToken>) -> laravel::Result<Redirect> {
    let (_, token) = AccessToken::issue(&user, &form.name).await?;

    // Shown once: only the token's hash is kept.
    inertia::flash("issued_token", token)?;

    Ok(redirect!(home::show))
}

pub async fn destroy(user: Authenticated<User>, access_token: AccessToken) -> laravel::Result<Redirect> {
    user.authorize(AccessTokenPolicy::delete, &access_token).await?;
    access_token.delete().await?;

    Ok(redirect!(home::show))
}
