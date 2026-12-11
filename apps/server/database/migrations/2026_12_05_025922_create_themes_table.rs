use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("themes", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.long_text("css");
            table.string("hash");
            table.timestamps();

            table.unique(["site_id", "hash"]);
        })
        .await
}
