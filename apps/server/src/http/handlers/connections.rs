use laravel::auth::Authenticated;
use laravel::prelude::*;

use crate::http::handlers::home;
use crate::models::{Connection, ConnectionPolicy, User};

pub async fn destroy(user: Authenticated<User>, connection: Connection) -> laravel::Result<Redirect> {
    user.authorize(ConnectionPolicy::delete, &connection).await?;
    connection.delete().await?;

    Ok(redirect!(home::show))
}
