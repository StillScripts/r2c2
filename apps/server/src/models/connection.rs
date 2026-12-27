use laravel::auth::{Access, policy};
use laravel::db;
use laravel::model::{BelongsTo, Faker, HasMany, IntoCreate, create, factory, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use super::access_token::{hash, use_is_stale};
use crate::models::{AuthorizationCode, User};
use crate::oauth::Client;

/// An assistant someone connected through OAuth (ADR-046). Deleting it ends its tokens.
#[model]
pub struct Connection {
    pub id: u64,
    pub user_id: u64,
    pub client_id: String,
    pub name: String,
    pub last_used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub user: BelongsTo<User>,
    #[has_many]
    pub tokens: HasMany<ConnectionToken>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TokenKind {
    Access,
    Refresh,
}

/// One of a connection's tokens. Only a hash is stored. Used refresh tokens stay until they
/// expire, so using one again is noticed.
#[model]
pub struct ConnectionToken {
    pub id: u64,
    pub connection_id: u64,
    pub kind: TokenKind,
    #[serde(skip)]
    pub token_hash: String,
    pub expires_at: Timestamp,
    pub used_at: Option<Timestamp>,
    /// Until when a used refresh token may be used once more, by an assistant that never got our
    /// answer.
    pub retry_until: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// What an assistant holds: an hour's access, and the means to renew it.
pub struct TokenPair {
    pub access: String,
    pub refresh: String,
}

impl TokenPair {
    pub const ACCESS_SECONDS: i64 = 60 * 60;
}

const ACCESS_PREFIX: &str = "loft_at_";
const REFRESH_PREFIX: &str = "loft_rt_";

impl Connection {
    /// Connects the assistant to the account, returning the connection with its first tokens. Call
    /// it in a transaction.
    pub(super) async fn open(user_id: u64, client_id: &str) -> laravel::Result<(Self, TokenPair)> {
        let connection = create!(Connection {
            user_id: user_id,
            client_id: client_id,
            name: Client::find(client_id).map_or(client_id, |client| client.name),
        })
        .await?;
        let tokens = connection.issue_tokens().await?;

        Ok((connection, tokens))
    }

    async fn issue_tokens(&self) -> laravel::Result<TokenPair> {
        let now = laravel::now();
        let pair = TokenPair {
            access: format!("{ACCESS_PREFIX}{}", str::random(40)),
            refresh: format!("{REFRESH_PREFIX}{}", str::random(40)),
        };
        create!(self.tokens() {
            kind: TokenKind::Access,
            token_hash: hash(&pair.access),
            expires_at: now.plus(TokenPair::ACCESS_SECONDS.seconds()),
        })
        .await?;
        create!(self.tokens() {
            kind: TokenKind::Refresh,
            token_hash: hash(&pair.refresh),
            expires_at: now.plus(60.days()),
        })
        .await?;

        Ok(pair)
    }

    /// The user an access token acts for, noting that its connection was used.
    pub async fn authenticate(access: &str) -> laravel::Result<Option<User>> {
        if !access.starts_with(ACCESS_PREFIX) {
            return Ok(None);
        }
        let Some((_, mut connection)) = ConnectionToken::live(access, TokenKind::Access).await? else {
            return Ok(None);
        };

        if use_is_stale(connection.last_used_at) {
            update!(connection {
                last_used_at: laravel::now()
            })
            .await?;
        }
        User::find(connection.user_id).await
    }

    /// Replaces a refresh token with a new pair, or `None` if it isn't this client's to use. Its
    /// assistant may use it once more within 30 seconds, in case our answer got lost. After that,
    /// someone else may hold a copy, so the connection ends.
    pub async fn renew(refresh: &str, client_id: &str) -> laravel::Result<Option<TokenPair>> {
        let Some((token, connection)) = ConnectionToken::live(refresh, TokenKind::Refresh).await? else {
            return Ok(None);
        };
        if connection.client_id != client_id {
            return Ok(None);
        }

        // Writes come first, as in `AuthorizationCode::redeem`, so racing requests take turns.
        db::transaction_with_attempts(3, async |_| {
            if token.spend().await? || token.spend_retry().await? {
                return Ok(Some(connection.issue_tokens().await?));
            }
            Self::end(connection.id, "a refresh token was used twice").await?;
            Ok(None)
        })
        .await
    }

    pub(super) async fn end(id: u64, reason: &'static str) -> laravel::Result<()> {
        if Self::query().filter(Self::id.eq(id)).delete().await? > 0 {
            tracing::warn!(connection = id, reason, "disconnected an assistant");
        }
        Ok(())
    }

    /// Deletes expired codes and tokens, and connections that can't be renewed. Runs hourly
    /// (`console::schedule`).
    pub async fn sweep() -> laravel::Result<()> {
        let now = laravel::now();
        AuthorizationCode::query()
            .filter(AuthorizationCode::expires_at.lt(now.clone()))
            .delete()
            .await?;
        ConnectionToken::query()
            .filter(ConnectionToken::expires_at.lt(now))
            .delete()
            .await?;
        Self::query().doesnt_have(Self::tokens).delete().await?;
        Ok(())
    }
}

impl ConnectionToken {
    /// The unexpired `token`, with its connection.
    async fn live(token: &str, kind: TokenKind) -> laravel::Result<Option<(Self, Connection)>> {
        let found = Self::first_where(Self::token_hash.eq(hash(token)) & Self::kind.eq(kind)).await?;
        let Some(token) = found.filter(|token| !token.expires_at.is_past()) else {
            return Ok(None);
        };
        let connection = Connection::find(token.connection_id).await?;
        Ok(connection.map(|connection| (token, connection)))
    }

    /// Uses a refresh token for the first time. That shows the assistant got it, so the one it
    /// replaced can't be retried any more.
    async fn spend(&self) -> laravel::Result<bool> {
        let now = laravel::now();
        let unused = Self::query().filter(Self::id.eq(self.id) & Self::used_at.is_null());
        let spent = update!(unused {
            used_at: now.clone(),
            retry_until: now.plus(30.seconds())
        })
        .await?
            == 1;
        if spent {
            let replaced = Self::query().filter(
                Self::connection_id.eq(self.connection_id) & Self::id.ne(self.id) & Self::retry_until.is_not_null(),
            );
            update!(replaced {
                retry_until: None::<Timestamp>
            })
            .await?;
        }
        Ok(spent)
    }

    /// Uses a refresh token once more, and the replacement that never arrived with it.
    async fn spend_retry(&self) -> laravel::Result<bool> {
        let retryable = Self::query().filter(Self::id.eq(self.id) & Self::retry_until.ge(laravel::now()));
        let spent = update!(retryable {
            retry_until: None::<Timestamp>
        })
        .await?
            == 1;
        if spent {
            let undelivered = Self::query().filter(
                Self::connection_id.eq(self.connection_id)
                    & Self::kind.eq(TokenKind::Refresh)
                    & Self::used_at.is_null(),
            );
            update!(undelivered {
                used_at: laravel::now()
            })
            .await?;
        }
        Ok(spent)
    }
}

pub struct ConnectionPolicy;

#[policy]
impl ConnectionPolicy {
    pub fn delete(user: &User, connection: &Connection) -> Access {
        if connection.user_id == user.id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Connection)]
pub struct ConnectionFactory;

impl ConnectionFactory {
    fn definition(_: &mut Faker) -> impl IntoCreate<Connection> {
        create!(Connection {
            user: User::factory(),
            client_id: "https://claude.ai/oauth/mcp-oauth-client-metadata",
            name: "Claude",
        })
    }
}
