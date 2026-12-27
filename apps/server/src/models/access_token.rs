use laravel::auth::{Access, policy};
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::User;

/// A personal access token that lets an assistant use the MCP server as its user. Only a hash
/// is stored, so the token itself is shown once, when it's made.
#[model]
pub struct AccessToken {
    pub id: u64,
    pub user_id: u64,
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
}

/// Starts every token, so a leaked one is easy to recognise.
const PREFIX: &str = "loft_";

impl AccessToken {
    /// Makes a token for `user`, returning it with the token itself.
    pub async fn issue(user: &User, name: &str) -> laravel::Result<(Self, String)> {
        let token = format!("{PREFIX}{}", str::random(40));
        let access_token = create!(user.access_tokens() {
            name: name.trim(),
            token_hash: hash(&token),
        })
        .await?;

        Ok((access_token, token))
    }

    /// The user a token belongs to, noting that the token was used.
    pub async fn authenticate(token: &str) -> laravel::Result<Option<User>> {
        let Some(mut access_token) = Self::first_where(Self::token_hash.eq(hash(token))).await? else {
            return Ok(None);
        };

        if use_is_stale(access_token.last_used_at) {
            update!(access_token {
                last_used_at: laravel::now()
            })
            .await?;
        }
        User::find(access_token.user_id).await
    }
}

/// Whether to note another use. It's a display hint, not an audit log, so it's written at most once
/// a minute, not on every request.
pub(super) fn use_is_stale(last_used_at: Option<Timestamp>) -> bool {
    last_used_at.is_none_or(|used| used.plus(1.minutes()).is_past())
}

pub(super) fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token))
}

pub struct AccessTokenPolicy;

#[policy]
impl AccessTokenPolicy {
    pub fn delete(user: &User, access_token: &AccessToken) -> Access {
        if access_token.user_id == user.id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(AccessToken)]
pub struct AccessTokenFactory;

impl AccessTokenFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<AccessToken> {
        create!(AccessToken {
            user: User::factory(),
            name: fake.word(),
            token_hash: hash(&str::random(40)),
        })
    }
}
