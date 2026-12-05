use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("sites", |table| {
            table.id();
            table.string("name");
            table.string("slug").unique();
            table.long_text("draft_css");
            // Constrained in a later migration, once `domains` exists.
            table.foreign_id("primary_domain_id").nullable();
            table.timestamp("launched_at").nullable();
            table.integer("revision").default(0);
            table.integer("synced_revision").default(0);
            table.timestamps();
        })
        .await
}
