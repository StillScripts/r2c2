use laravel::db::AnyTransaction;

// `sites` and `pages` point at tables that point back at them, so these keys come last.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("sites", |table| {
            table
                .foreign(["primary_domain_id"])
                .references("domains", ["id"])
                .null_on_delete();
        })
        .await?;

    tx.schema()
        .alter("pages", |table| {
            table
                .foreign(["live_version_id"])
                .references("page_versions", ["id"])
                .null_on_delete();
        })
        .await
}
