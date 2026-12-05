use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::{AccessToken, User};

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let access_tokens = user
        .access_tokens()
        .order_by(AccessToken::created_at.desc())
        .get()
        .await?;

    Ok(inertia::render(
        "Home",
        props! {
            view => user.view,
            access_tokens,
            mcp_url => laravel::url::to("/api/mcp"),
        },
    ))
}
