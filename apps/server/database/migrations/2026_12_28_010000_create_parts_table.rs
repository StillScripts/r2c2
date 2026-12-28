use laravel::db::Transaction;

/// Shared parts, their versions and each time one went live, plus what live pages were rendered
/// from, so a changed part can rebuild them without publishing their drafts (ADR-047).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("parts", |table| {
            table.id();
            table.foreign_id("site_id").constrained().cascade_on_delete();
            table.string("name");
            table.long_text("draft_html");
            table.foreign_id("live_version_id").nullable();
            table.timestamps();

            table.unique(["site_id", "name"]);
        })
        .await?;

    tx.schema()
        .create("part_versions", |table| {
            table.id();
            table.foreign_id("part_id").constrained().cascade_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.long_text("html");
            table.string("hash");
            table.timestamps();

            table.unique(["part_id", "hash"]);
        })
        .await?;

    tx.schema()
        .alter("parts", |table| {
            table
                .foreign(["live_version_id"])
                .references("part_versions", ["id"])
                .null_on_delete();
        })
        .await?;

    tx.schema()
        .create("part_releases", |table| {
            table.id();
            table.foreign_id("part_id").constrained().cascade_on_delete();
            table.foreign_id("part_version_id").constrained().cascade_on_delete();
            table
                .foreign_id("user_id")
                .nullable()
                .references("users")
                .null_on_delete();
            table.timestamps();

            table.index(["part_id", "created_at"]);
        })
        .await?;

    tx.schema()
        .alter("page_versions", |table| {
            table.long_text("source_html").nullable();
        })
        .await?;

    tx.schema()
        .alter("releases", |table| {
            table
                .foreign_id("part_release_id")
                .nullable()
                .constrained()
                .null_on_delete();
        })
        .await
}
