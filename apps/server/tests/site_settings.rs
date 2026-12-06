use app::models::{AuditLog, MemberError, Role, Site, User};
use laravel::model::create;
use laravel::testing::prelude::*;

/// The site's audit entries, oldest first, as `(action, subject, actor)`.
async fn audit(site: &Site) -> laravel::Result<Vec<(String, String, Option<u64>)>> {
    Ok(site
        .audit_logs()
        .order_by(AuditLog::id)
        .get()
        .await?
        .into_iter()
        .map(|entry| (entry.action, entry.subject, entry.user_id))
        .collect())
}

fn entry(action: &str, subject: &str, actor: Option<&User>) -> (String, String, Option<u64>) {
    (action.into(), subject.into(), actor.map(|user| user.id))
}

#[laravel::test]
async fn making_a_site_records_who_made_it(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let site = Site::create_for(&owner, "Harbour Bakery", Some(&owner)).await?;
    let made_by_staff = Site::create_for(&owner, "Coast Cafe", None).await?;

    assert_eq!(
        audit(&site).await?,
        [entry("site.created", "Harbour Bakery", Some(&owner))]
    );
    assert_eq!(
        audit(&made_by_staff).await?,
        [entry("site.created", "Coast Cafe", None)]
    );

    Ok(())
}

#[laravel::test]
async fn renaming_keeps_the_slug_and_is_audited(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let mut site = Site::create_for(&owner, "Harbour Bakery", None).await?;

    site.rename("  Harbour Bread  ", Some(&owner)).await?;
    site.rename("Harbour Bread", Some(&owner)).await?;

    let site = Site::find_or_fail(site.id).await?;
    assert_eq!(
        (site.name.as_str(), site.slug.as_str()),
        ("Harbour Bread", "harbour-bakery")
    );
    assert_eq!(
        audit(&site).await?[1..],
        [entry("site.renamed", "Harbour Bakery → Harbour Bread", Some(&owner))]
    );

    Ok(())
}

#[laravel::test]
async fn a_name_is_one_to_255_characters(_app: Application) -> laravel::Result<()> {
    assert_eq!(Site::valid_name("  Bakery "), Some("Bakery"));
    assert_eq!(Site::valid_name("   "), None);
    assert_eq!(Site::valid_name(&"a".repeat(255)).map(str::len), Some(255));
    assert_eq!(Site::valid_name(&"a".repeat(256)), None);

    let mut site = Site::factory().create().await?;
    assert!(site.rename(" ", None).await.is_err());

    Ok(())
}

#[laravel::test]
async fn owners_add_change_and_remove_members(_app: Application) -> laravel::Result<()> {
    let owner = create!(User::factory() { email: "owner@example.com" }).await?;
    let ada = create!(User::factory() { email: "ada@example.com" }).await?;
    let site = Site::create_for(&owner, "Harbour Bakery", None).await?;

    assert_eq!(
        site.add_member(&ada, Role::Editor, Some(&owner)).await?,
        Ok(Role::Editor)
    );
    assert_eq!(
        site.add_member(&ada, Role::Owner, Some(&owner)).await?,
        Err(MemberError::AlreadyMember)
    );
    assert_eq!(site.role_of(&ada).await?, Some(Role::Editor));

    site.change_role(&ada, Role::Owner, Some(&owner)).await??;
    assert_eq!(site.role_of(&ada).await?, Some(Role::Owner));

    site.remove_member(&ada, Some(&owner)).await??;
    assert_eq!(site.role_of(&ada).await?, None);
    assert_eq!(
        site.remove_member(&ada, Some(&owner)).await?,
        Err(MemberError::NotMember)
    );
    assert_eq!(
        site.change_role(&ada, Role::Editor, Some(&owner)).await?,
        Err(MemberError::NotMember)
    );

    assert_eq!(
        audit(&site).await?[1..],
        [
            entry("member.added", "ada@example.com (editor)", Some(&owner)),
            entry("member.role_changed", "ada@example.com: editor → owner", Some(&owner)),
            entry("member.removed", "ada@example.com", Some(&owner)),
        ]
    );

    Ok(())
}

#[laravel::test]
async fn a_site_keeps_at_least_one_owner(_app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let other = User::factory().create().await?;
    let site = Site::create_for(&owner, "Harbour Bakery", None).await?;

    assert_eq!(
        site.change_role(&owner, Role::Editor, Some(&owner)).await?,
        Err(MemberError::LastOwner)
    );
    assert_eq!(
        site.remove_member(&owner, Some(&owner)).await?,
        Err(MemberError::LastOwner)
    );

    site.add_member(&other, Role::Owner, Some(&owner)).await??;
    site.change_role(&owner, Role::Editor, Some(&owner)).await??;
    assert_eq!(site.role_of(&owner).await?, Some(Role::Editor));

    Ok(())
}

#[laravel::test]
async fn the_first_member_becomes_the_owner(_app: Application) -> laravel::Result<()> {
    let site = Site::factory().create().await?;
    let first = User::factory().create().await?;

    assert_eq!(site.add_member(&first, Role::Editor, None).await?, Ok(Role::Owner));
    assert_eq!(audit(&site).await?[0].2, None);

    Ok(())
}
