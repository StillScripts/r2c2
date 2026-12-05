use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("forms", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.string("name");
            table.json("fields");
            table.timestamps();

            table.unique(["site_id", "name"]);
        })
        .await
}
