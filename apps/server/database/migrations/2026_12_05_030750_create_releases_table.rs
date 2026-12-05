use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("releases", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table
                .foreign_id("page_version_id")
                .nullable()
                .constrained()
                .restrict_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["page_id", "created_at"]);
        })
        .await
}
