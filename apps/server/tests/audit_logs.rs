use app::models::{AuditLog, Site, User};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_site_loads_its_audit_log(_app: Application) -> laravel::Result<()> {
    let mut site = Site::factory().create().await?;
    let user = User::factory().create().await?;
    create!(AuditLog::factory() { site: &site, user_id: user.id }).await?;

    site.load(Site::audit_logs.with(AuditLog::user)).await?;

    assert_eq!(site.audit_logs.len(), 1);
    assert_eq!(site.audit_logs[0].user.as_ref().map(|user| user.id), Some(user.id));

    Ok(())
}

#[laravel::test]
async fn deleting_the_actor_keeps_the_entry(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;
    let entry = create!(AuditLog::factory() { user_id: user.id }).await?;

    user.delete().await?;

    assert_eq!(AuditLog::find_or_fail(entry.id).await?.user_id, None);

    Ok(())
}

#[laravel::test]
async fn deleting_a_site_removes_its_audit_log(_app: Application) -> laravel::Result<()> {
    let entry = AuditLog::factory().create().await?;

    Site::find_or_fail(entry.site_id).await?.delete().await?;

    assert_eq!(AuditLog::query().count().await?, 0);

    Ok(())
}
