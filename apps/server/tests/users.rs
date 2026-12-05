use app::models::{User, View};
use laravel::testing::prelude::*;

#[laravel::test]
async fn a_new_user_sees_the_harbour_view(_app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    assert_eq!(user.view, View::Harbour);

    Ok(())
}
