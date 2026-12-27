use laravel::db::Transaction;

/// Assistants connected through OAuth, the tokens they hold, and the codes that connect them
/// (ADR-046).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("connections", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table.string("client_id");
            table.string("name");
            table.timestamp("last_used_at").nullable();
            table.timestamps();

            table.index(["user_id"]);
        })
        .await?;

    tx.schema()
        .create("connection_tokens", |table| {
            table.id();
            table.foreign_id("connection_id").constrained().cascade_on_delete();
            table.string("kind");
            table.string("token_hash").unique();
            table.timestamp("expires_at");
            table.timestamp("used_at").nullable();
            table.timestamp("retry_until").nullable();
            table.timestamps();

            table.index(["connection_id"]);
            table.index(["expires_at"]);
        })
        .await?;

    tx.schema()
        .create("authorization_codes", |table| {
            table.id();
            table.foreign_id("user_id").constrained().cascade_on_delete();
            table
                .foreign_id("connection_id")
                .nullable()
                .constrained()
                .null_on_delete();
            table.string("client_id");
            table.string("redirect_uri");
            table.string("code_hash").unique();
            table.string("code_challenge");
            table.timestamp("expires_at");
            table.timestamp("used_at").nullable();
            table.timestamps();

            table.index(["user_id"]);
            table.index(["connection_id"]);
        })
        .await
}
