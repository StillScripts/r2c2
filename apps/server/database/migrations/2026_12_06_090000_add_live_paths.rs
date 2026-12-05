use laravel::db::AnyTransaction;

/// Where each page is served, so a page moved with `update_page` keeps serving at its old path
/// until its next release (plan: port-publishing-to-laravel).
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("pages", |table| {
            table.string("live_path").nullable();
        })
        .await?;

    tx.schema()
        .alter("releases", |table| {
            table.string("path").default("");
        })
        .await
}
