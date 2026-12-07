use laravel::db::seeder;
use laravel::model::create;

use crate::models::{Site, User};

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    // User::factory().count(10).create().await?;

    let user = create!(User::factory() {
        name: "Test User",
        email: "test@example.com",
    })
    .await?;

    // Its pages come from `site:import r2c2 ../../sites/r2c2`, which needs the pipeline Worker
    Site::create_for(&user, "R2C2", None).await?;

    Ok(())
}
