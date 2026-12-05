use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("page_versions", |table| {
            table.id();
            table.foreign_id("page_id").constrained().cascade_on_delete();
            table.foreign_id("theme_id").constrained().restrict_on_delete();
            table.foreign_id("stylesheet_id").constrained().restrict_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.long_text("html");
            table.string("hash");
            table.string("title");
            table.text("description").nullable();
            table.json("forms");
            table.timestamps();

            table.unique(["page_id", "hash"]);
        })
        .await
}
