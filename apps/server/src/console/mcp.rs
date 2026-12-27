use laravel::config::app::Environment;
use laravel::console::{Console, command};
use laravel::model::{create, joined};

use crate::models::{AccessToken, Membership, Role, Site, User};
use crate::oauth;

const SITE: &str = "MCP Test";
const SITE_SLUG: &str = "mcp-test";
const TOKEN: &str = "MCP test account";

/// Make an owner, an editor and a non-member of a test site, and print how to connect as each.
/// Running it again resets their roles and replaces their tokens. Local only.
#[command("mcp:test-accounts")]
pub async fn mcp_test_accounts(console: &mut Console) -> laravel::Result<u8> {
    if !matches!(laravel::config().app.env, Environment::Local | Environment::Testing) {
        console.error("Test accounts have a known password, so they're only for APP_ENV=local.");
        return Ok(1);
    }

    let owner = account("owner").await?;
    let editor = account("editor").await?;
    let stranger = account("stranger").await?;

    let site = match Site::first_where(Site::slug.eq(SITE_SLUG)).await? {
        Some(site) => site,
        None => Site::create_for(&owner, SITE, None).await?,
    };
    site.users()
        .sync([
            (&owner, joined!(Membership { role: Role::Owner })),
            (&editor, joined!(Membership { role: Role::Editor })),
        ])
        .await?;

    let url = oauth::mcp_url();
    for (role, user) in [("owner", &owner), ("editor", &editor), ("stranger", &stranger)] {
        user.access_tokens()
            .filter(AccessToken::name.eq(TOKEN))
            .delete()
            .await?;
        let (_, token) = AccessToken::issue(user, TOKEN).await?;
        console.line(format!(
            r#"claude mcp add --transport http loft-{role} {url} --header "Authorization: Bearer {token}""#
        ));
    }

    console.success(format!(
        "`{SITE_SLUG}` has an owner and an editor, and the stranger isn't on it. Sign in as {}, {} or {} with `password`.",
        owner.email, editor.email, stranger.email
    ));
    Ok(0)
}

async fn account(role: &str) -> laravel::Result<User> {
    User::first_or_create(
        User::email.eq(format!("mcp-{role}@example.com")),
        create!(User {
            name: format!("MCP {role}"),
            email_verified_at: laravel::now(),
            password: "password",
            ..
        }),
    )
    .await
}
