use app::migrations::{needed_by, refuse_pending};
use laravel::db;
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_migrated_database_is_accepted(_app: Application) -> laravel::Result<()> {
    refuse_pending().await
}

#[laravel::test]
async fn pending_migrations_are_refused_by_name(_app: Application) -> laravel::Result<()> {
    db::query!("DELETE FROM migrations WHERE migration LIKE '%add_live_paths' OR migration LIKE '%create_media_table'")
        .statement()
        .await?;

    let error = refuse_pending().await.expect_err("the database is behind");

    assert_eq!(
        error.to_string(),
        "The database is missing migrations: 2026_12_06_090000_add_live_paths, \
         2026_12_13_040000_create_media_table. Run the `migrate` command, then start again."
    );
    Ok(())
}

#[laravel::test]
async fn a_database_that_never_migrated_is_refused(_app: Application) -> laravel::Result<()> {
    db::query!("DROP TABLE migrations").statement().await?;

    let error = refuse_pending().await.expect_err("nothing has run");

    assert!(error.to_string().contains("0001_01_01_000000_create_users_table"));
    Ok(())
}

#[laravel::test]
async fn a_newer_database_is_accepted_so_a_release_can_roll_back(_app: Application) -> laravel::Result<()> {
    db::query!("INSERT INTO migrations (migration, batch) VALUES ('2999_01_01_000000_from_a_newer_release', 2)")
        .statement()
        .await?;

    refuse_pending().await
}

#[test]
fn only_the_server_and_the_queue_worker_need_every_migration() {
    let needed = |line: &str| needed_by(&line.split_whitespace().map(str::to_owned).collect::<Vec<_>>());

    for line in ["", "serve", "--port 8080", "-q", "queue:work --once", "-nv queue:work"] {
        assert!(needed(line), "`{line}` should check");
    }
    for line in [
        "migrate --force",
        "-n migrate",
        "migrate:status",
        "key:generate",
        "--help",
        "queue:work --help",
    ] {
        assert!(!needed(line), "`{line}` should run on any database");
    }
}
