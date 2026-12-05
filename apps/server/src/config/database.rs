use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{self, Env};

#[config::section]
fn database(env: &Env) -> Database {
    let mut database = Database::from_env(env);
    database.default = env.get("DB_CONNECTION").unwrap_or_else(|| "sqlite".into());

    // Relative SQLite paths resolve against the app's base path; `mode=rwc` creates the file.
    database
        .add_connection(
            "sqlite",
            ConnectionConfig::new("sqlite://database/database.sqlite?mode=rwc"),
        )
        .apply_env(env);

    database
}
