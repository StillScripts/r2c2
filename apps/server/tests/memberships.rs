use app::models::{Membership, Role, Site, User};
use laravel::db;
use laravel::model::joined;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_member_joins_a_site_with_a_role(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let user = User::factory().create().await?;

    site.users()
        .attach((&user, joined!(Membership { role: Role::Owner })))
        .await?;
    site.load(Site::users).await?;

    assert_eq!(site.users.len(), 1);
    assert_eq!(site.users[0].id, user.id);
    assert_eq!(site.users[0].join.role, Role::Owner);

    Ok(())
}

#[laravel::test]
async fn a_user_joins_a_site_only_once(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;

    site.users()
        .attach((&user, joined!(Membership { role: Role::Owner })))
        .await?;
    let error = site
        .users()
        .attach((&user, joined!(Membership { role: Role::Editor })))
        .await
        .unwrap_err();

    assert!(db::is_unique_violation(&error));

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_memberships(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let user = User::factory().create().await?;
    site.users()
        .attach((&user, joined!(Membership { role: Role::Editor })))
        .await?;

    site.delete().await?;

    assert_eq!(user.sites().count().await?, 0);

    Ok(())
}
