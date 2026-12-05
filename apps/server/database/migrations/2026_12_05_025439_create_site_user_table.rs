use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("site_user", |table| {
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.enumeration("role", ["owner", "editor"]);
            table.timestamps();

            table.unique(["site_id", "user_id"]);
        })
        .await
}
