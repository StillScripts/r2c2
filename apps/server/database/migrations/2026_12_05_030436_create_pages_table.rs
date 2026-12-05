use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("pages", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.string("title");
            table.text("description").nullable();
            table.string("slug");
            table.string("path");
            table.long_text("draft_html");
            // Constrained in a later migration, once `page_versions` exists.
            table.foreign_id("live_version_id").nullable();
            table.timestamps();

            table.unique(["site_id", "slug"]);
            table.unique(["site_id", "path"]);
        })
        .await
}
