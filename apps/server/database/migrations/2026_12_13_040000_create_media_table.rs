use laravel::db::Transaction;

/// Each site's images, stored in R2 under the site's assets and named by their hash (ADR-043).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("media", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.string("hash");
            table.string("extension");
            table.big_integer("bytes");
            table.integer("width");
            table.integer("height");
            table.string("name");
            table.timestamps();

            table.unique(["site_id", "hash"]);
            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("media_uploads", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("key").unique();
            table.string("name");
            table.timestamp("expires_at");
            table.timestamps();

            table.index(["site_id"]);
            table.index(["user_id"]);
        })
        .await
}
