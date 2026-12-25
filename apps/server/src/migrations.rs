use std::collections::HashSet;

use laravel::{Error, db};

/// Whether these arguments run the server or the queue worker, which can't work on an old schema.
/// Every other command still runs, `migrate` above all.
pub fn needed_by(arguments: impl IntoIterator<Item = String>) -> bool {
    let arguments: Vec<_> = arguments.into_iter().collect();
    if arguments
        .iter()
        .any(|argument| matches!(argument.as_str(), "-h" | "--help" | "-V" | "--version"))
    {
        return false;
    }

    // The framework serves when there's no command, or only options such as `--port 8080`...
    match arguments.iter().find(|argument| !is_global_option(argument)) {
        Some(argument) => argument.starts_with('-') || matches!(argument.as_str(), "serve" | "queue:work"),
        None => true,
    }
}

fn is_global_option(argument: &str) -> bool {
    matches!(argument, "--no-interaction" | "--quiet" | "--verbose")
        || argument
            .strip_prefix('-')
            .is_some_and(|flags| !flags.is_empty() && flags.chars().all(|flag| "nqv".contains(flag)))
}

/// Fails with the names of the migrations this build has and the database hasn't run.
pub async fn refuse_pending() -> laravel::Result<()> {
    let pending = pending().await?;
    if pending.is_empty() {
        return Ok(());
    }

    Err(Error::msg(format!(
        "The database is missing migrations: {}. Run the `migrate` command, then start again.",
        pending.join(", ")
    )))
}

async fn pending() -> laravel::Result<Vec<&'static str>> {
    let ran: HashSet<String> = if db::default_connection()?.schema().has_table("migrations").await? {
        db::query!("SELECT migration FROM migrations")
            .select()
            .await?
            .iter()
            .map(|row| row.try_get("migration"))
            .collect::<Result<_, _>>()?
    } else {
        HashSet::new()
    };

    Ok(env!("MIGRATIONS")
        .split(',')
        .filter(|name| !ran.contains(*name))
        .collect())
}
