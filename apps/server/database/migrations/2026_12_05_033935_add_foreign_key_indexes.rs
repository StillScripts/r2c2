use laravel::db::AnyTransaction;

// Foreign keys get no index of their own. These are the ones that relationships load by or that
// deletes cascade or check through; the rest are covered by the first column of a unique index.
pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("site_user", |table| {
            table.index(["user_id"]);
        })
        .await?;
    tx.schema()
        .alter("domains", |table| {
            table.index(["site_id"]);
        })
        .await?;
    tx.schema()
        .alter("stylesheets", |table| {
            table.index(["theme_id"]);
        })
        .await?;
    tx.schema()
        .alter("page_versions", |table| {
            table.index(["stylesheet_id"]);
        })
        .await?;
    tx.schema()
        .alter("form_page", |table| {
            table.index(["page_id"]);
        })
        .await?;
    tx.schema()
        .alter("enquiries", |table| {
            table.index(["form_id", "created_at"]);
            table.index(["page_id"]);
        })
        .await
}
