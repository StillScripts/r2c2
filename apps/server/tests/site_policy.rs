use app::models::{Membership, Role, Site, SitePolicy, User};
use laravel::auth::Access;
use laravel::model::joined;
use laravel::testing::prelude::*;

/// Who may do what on a site (spec 8.6), for each role and for someone who isn't a member.
#[laravel::test]
async fn each_role_may_do_what_the_spec_says(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let owner = User::factory().create().await?;
    let editor = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    site.users()
        .attach((&owner, joined!(Membership { role: Role::Owner })))
        .await?;
    site.users()
        .attach((&editor, joined!(Membership { role: Role::Editor })))
        .await?;

    let allow = Access::allow();
    let refuse = Access::deny("Only the site's owners can do that.");
    let hidden = Access::deny_as_not_found();

    let checks = [
        ("view", SitePolicy::view(&owner, &site).await?, &allow),
        ("view", SitePolicy::view(&editor, &site).await?, &allow),
        ("view", SitePolicy::view(&stranger, &site).await?, &hidden),
        ("edit_pages", SitePolicy::edit_pages(&owner, &site).await?, &allow),
        ("edit_pages", SitePolicy::edit_pages(&editor, &site).await?, &allow),
        ("edit_pages", SitePolicy::edit_pages(&stranger, &site).await?, &hidden),
        ("publish", SitePolicy::publish(&owner, &site).await?, &allow),
        ("publish", SitePolicy::publish(&editor, &site).await?, &allow),
        ("publish", SitePolicy::publish(&stranger, &site).await?, &hidden),
        (
            "handle_enquiries",
            SitePolicy::handle_enquiries(&owner, &site).await?,
            &allow,
        ),
        (
            "handle_enquiries",
            SitePolicy::handle_enquiries(&editor, &site).await?,
            &allow,
        ),
        (
            "handle_enquiries",
            SitePolicy::handle_enquiries(&stranger, &site).await?,
            &hidden,
        ),
        ("update", SitePolicy::update(&owner, &site).await?, &allow),
        ("update", SitePolicy::update(&editor, &site).await?, &refuse),
        ("update", SitePolicy::update(&stranger, &site).await?, &hidden),
        (
            "manage_members",
            SitePolicy::manage_members(&owner, &site).await?,
            &allow,
        ),
        (
            "manage_members",
            SitePolicy::manage_members(&editor, &site).await?,
            &refuse,
        ),
        (
            "manage_members",
            SitePolicy::manage_members(&stranger, &site).await?,
            &hidden,
        ),
        (
            "manage_domains",
            SitePolicy::manage_domains(&owner, &site).await?,
            &allow,
        ),
        (
            "manage_domains",
            SitePolicy::manage_domains(&editor, &site).await?,
            &refuse,
        ),
        (
            "manage_domains",
            SitePolicy::manage_domains(&stranger, &site).await?,
            &hidden,
        ),
    ];
    for (ability, access, expected) in checks {
        assert_eq!(&access, expected, "{ability}");
    }

    Ok(())
}

#[laravel::test]
async fn a_membership_of_another_site_counts_for_nothing(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let other = Site::factory().create().await?;
    let user = User::factory().create().await?;
    other
        .users()
        .attach((&user, joined!(Membership { role: Role::Owner })))
        .await?;

    assert_eq!(SitePolicy::view(&user, &site).await?, Access::deny_as_not_found());
    assert_eq!(SitePolicy::update(&user, &site).await?, Access::deny_as_not_found());

    Ok(())
}
