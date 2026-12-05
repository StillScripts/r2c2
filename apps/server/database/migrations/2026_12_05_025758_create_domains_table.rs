use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("domains", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.string("hostname").unique();
            table.timestamp("verified_at").nullable();
            table.timestamps();
        })
        .await
}
