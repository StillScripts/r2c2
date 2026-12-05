use laravel::auth::Authenticated;
use laravel::inertia;
use laravel::prelude::*;
use serde::Serialize;

use crate::http::handlers::home;
use crate::models::{AccessToken, AccessTokenPolicy, User};

#[laravel::input]
#[validate(anyone)]
pub struct NewAccessToken {
    #[validate(required, max_length(100))]
    name: String,
}

/// A token just made, which Home shows once.
#[derive(Serialize)]
struct Issued {
    name: String,
    token: String,
}

pub async fn store(user: Authenticated<User>, Valid(form): Valid<NewAccessToken>) -> laravel::Result<Redirect> {
    let (access_token, token) = AccessToken::issue(&user, &form.name).await?;

    inertia::flash("issued", Issued { name: access_token.name, token })?;

    Ok(redirect!(home::show))
}

pub async fn destroy(user: Authenticated<User>, access_token: AccessToken) -> laravel::Result<Redirect> {
    user.authorize(AccessTokenPolicy::delete, &access_token).await?;
    access_token.delete().await?;

    Ok(redirect!(home::show))
}
