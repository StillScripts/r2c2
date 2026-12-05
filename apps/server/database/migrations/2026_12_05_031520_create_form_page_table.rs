use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("form_page", |table| {
            table.foreign_id("form_id").constrained().cascade_on_delete();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.timestamps();

            table.unique(["form_id", "page_id"]);
        })
        .await
}
