use laravel::auth::Authenticated;
use laravel::inertia::{self, Page, props};

use crate::models::{AccessToken, Connection, SiteSummary, User};
use crate::oauth;

#[laravel::auth::page(home)]
pub async fn show(user: Authenticated<User>) -> laravel::Result<Page> {
    let sites = SiteSummary::all_for(&user).await?;
    let connections = user.connections().order_by(Connection::created_at.desc()).get().await?;
    let access_tokens = user
        .access_tokens()
        .order_by(AccessToken::created_at.desc())
        .get()
        .await?;

    Ok(inertia::render(
        "Home",
        props! {
            view => user.view,
            sites,
            connections,
            access_tokens,
            mcp_url => oauth::mcp_url(),
        },
    ))
}
