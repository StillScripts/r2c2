use app::models::{AccessToken, Role, Site, User};
use laravel::testing::prelude::*;

const EMAILS: [&str; 3] = [
    "mcp-owner@example.com",
    "mcp-editor@example.com",
    "mcp-stranger@example.com",
];

/// Runs the command and returns the token it prints for each account, in order.
async fn tokens(app: &Application) -> Vec<String> {
    let result = app.command_args(["mcp:test-accounts"]).await;
    result.assert_successful();
    result
        .output()
        .lines()
        .map(|line| {
            let (_, token) = line.split_once("Bearer ").expect("a token");
            token.trim_end_matches('"').to_owned()
        })
        .collect()
}

async fn account(email: &str) -> laravel::Result<User> {
    Ok(User::by_email(email).await?.expect("the account"))
}

async fn test_site() -> laravel::Result<Site> {
    Ok(Site::first_where(Site::slug.eq("mcp-test")).await?.expect("the site"))
}

async fn roles() -> laravel::Result<Vec<Option<Role>>> {
    let site = test_site().await?;
    let mut roles = Vec::new();
    for email in EMAILS {
        roles.push(site.role_of(&account(email).await?).await?);
    }
    Ok(roles)
}

#[laravel::test]
async fn it_makes_an_owner_an_editor_and_a_stranger_with_tokens(app: Application) -> laravel::Result<()> {
    let tokens = tokens(&app).await;

    assert_eq!(tokens.len(), 3);
    for (token, email) in tokens.iter().zip(EMAILS) {
        let user = AccessToken::authenticate(token).await?.expect("a working token");
        assert_eq!(user.email, email);
    }
    assert_eq!(roles().await?, [Some(Role::Owner), Some(Role::Editor), None]);
    Ok(())
}

#[laravel::test]
async fn running_it_again_resets_roles_and_replaces_tokens(app: Application) -> laravel::Result<()> {
    let old = tokens(&app).await;
    let site = test_site().await?;
    let owner = account("mcp-owner@example.com").await?;
    let editor = account("mcp-editor@example.com").await?;
    let stranger = account("mcp-stranger@example.com").await?;
    site.change_role(&editor, Role::Owner, None).await?.unwrap();
    site.remove_member(&owner, None).await?.unwrap();
    site.add_member(&stranger, Role::Editor, None).await?.unwrap();

    let new = tokens(&app).await;

    assert_eq!(roles().await?, [Some(Role::Owner), Some(Role::Editor), None]);
    assert_eq!(User::query().count().await?, 3);
    for token in &old {
        assert!(AccessToken::authenticate(token).await?.is_none());
    }
    for token in &new {
        assert!(AccessToken::authenticate(token).await?.is_some());
    }
    Ok(())
}

/// `refresh_database` won't run in production, so this app has an empty database.
fn production_app() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("APP_ENV", "production"), ("DATABASE_URL", "sqlite::memory:")])
        .create()
}

#[laravel::test(app = production_app)]
async fn it_refuses_to_run_in_production(app: Application) {
    app.command_args(["mcp:test-accounts"])
        .await
        .assert_exit_code(1)
        .assert_error_output_contains("APP_ENV=local");
}
