use laravel::db::Transaction;

/// A client domain's Cloudflare for SaaS custom hostname, and what Cloudflare last said about it.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("domains", |table| {
            table.string("cloudflare_id").nullable();
            table.string("status").nullable();
            table.text("problem").nullable();
            table.timestamp("checked_at").nullable();
        })
        .await
}
