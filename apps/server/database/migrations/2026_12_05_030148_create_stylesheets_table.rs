use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("stylesheets", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.foreign_id("theme_id").constrained().restrict_on_delete();
            table.long_text("css");
            table.string("hash");
            table.timestamps();

            table.unique(["site_id", "hash"]);
        })
        .await
}
