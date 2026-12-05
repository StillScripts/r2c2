use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("enquiries", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.foreign_id("form_id").constrained().cascade_on_delete();
            table
                .foreign_id("page_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.json("data");
            table.text("referrer").nullable();
            table.json("utm");
            table.string("fingerprint");
            table.timestamp("handled_at").nullable();
            table
                .foreign_id("handled_by_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["site_id", "handled_at", "created_at"]);
            table.index(["site_id", "fingerprint", "created_at"]);
        })
        .await
}
