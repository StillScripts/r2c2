use laravel::auth::{Authenticatable, MustVerifyEmail, RememberToken};
use laravel::hash::PasswordHash;
use laravel::mail::Address;
use laravel::model::{BelongsToMany, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::{AccessToken, AuthorizationCode, Connection, Membership, Site};

/// The backdrop behind the editor.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum View {
    Harbour,
    Coast,
    Alps,
}

#[model]
#[derive(Authenticatable, MustVerifyEmail)]
pub struct User {
    pub id: u64,
    pub name: String,
    pub email: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    #[default]
    pub view: View,
    /// The first account to sign up. Shown as a badge; grants nothing yet.
    #[default]
    pub is_admin: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub sites: BelongsToMany<Site, Membership>,
    #[has_many]
    pub access_tokens: HasMany<AccessToken>,
    #[has_many]
    pub authorization_codes: HasMany<AuthorizationCode>,
    #[has_many]
    pub connections: HasMany<Connection>,
}

impl User {
    /// Records that the member owns their address, unless they already proved it.
    pub async fn mark_email_verified(&mut self) -> laravel::Result<()> {
        if self.has_verified_email() {
            return Ok(());
        }
        update!(self {
            email_verified_at: Some(Timestamp::now())
        })
        .await
    }

    /// Disconnects every assistant connected through OAuth, and any still connecting.
    pub async fn disconnect_assistants(&self) -> laravel::Result<()> {
        self.authorization_codes().delete().await?;
        self.connections().delete().await?;
        Ok(())
    }

    /// The account with `email`, matched as sign-up stores it: trimmed and lowercased (spec 6.14).
    pub async fn by_email(email: &str) -> laravel::Result<Option<Self>> {
        User::first_where(User::email.eq(email.trim().to_lowercase())).await
    }
}

impl From<&User> for Address {
    fn from(user: &User) -> Self {
        Address::new(&user.email).with_name(&user.name)
    }
}

#[factory(User)]
pub struct UserFactory;

impl UserFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<User> {
        create!(User {
            name: fake.name(),
            email: fake.unique().email(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|user, _| user.email_verified_at(None::<Timestamp>))
    }
}
