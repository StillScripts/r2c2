use laravel::db;
use laravel::model::{create, model, update};
use laravel::prelude::*;
use laravel::str;
use laravel::time::Timestamp;

use super::access_token::hash;
use crate::models::{Connection, TokenPair, User};
use crate::oauth::{self, AuthorizationRequest};

/// What an assistant gets when someone lets it connect, to swap for tokens. It lasts a minute and
/// works once. Only a hash is stored.
#[model]
pub struct AuthorizationCode {
    pub id: u64,
    pub user_id: u64,
    /// The connection it made, so using it again can end that connection.
    pub connection_id: Option<u64>,
    pub client_id: String,
    pub redirect_uri: String,
    #[serde(skip)]
    pub code_hash: String,
    pub code_challenge: String,
    pub expires_at: Timestamp,
    pub used_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

impl AuthorizationCode {
    /// Makes a code that lets the assistant behind `request` connect as `user`.
    pub async fn issue(user: &User, request: &AuthorizationRequest) -> laravel::Result<String> {
        let code = str::random(43);
        create!(user.authorization_codes() {
            client_id: request.client.id,
            redirect_uri: &request.redirect_uri,
            code_hash: hash(&code),
            code_challenge: &request.code_challenge,
            expires_at: laravel::now().plus(1.minutes()),
        })
        .await?;

        Ok(code)
    }

    /// Swaps `code` for a new connection's tokens, or `None` if it isn't this client's to use. A
    /// code used twice may have been stolen, so the connection it made ends.
    pub async fn redeem(
        code: &str,
        client_id: &str,
        redirect_uri: &str,
        verifier: &str,
    ) -> laravel::Result<Option<TokenPair>> {
        let Some(code) = Self::first_where(Self::code_hash.eq(hash(code)) & Self::client_id.eq(client_id)).await?
        else {
            return Ok(None);
        };
        if code.used_at.is_none()
            && (code.expires_at.is_past()
                || code.redirect_uri != redirect_uri
                || !oauth::proves(verifier, &code.code_challenge))
        {
            return Ok(None);
        }

        // The write comes first, so SQLite takes its write lock before anything is read and two
        // requests can't both find the code unused.
        db::transaction_with_attempts(3, async |_| {
            let unused = Self::query().filter(Self::id.eq(code.id) & Self::used_at.is_null());
            let claimed = update!(unused {
                used_at: laravel::now()
            })
            .await?
                == 1;
            if claimed {
                let (connection, tokens) = Connection::open(code.user_id, client_id).await?;
                update!(Self::query().filter(Self::id.eq(code.id)) { connection_id: connection.id }).await?;
                return Ok(Some(tokens));
            }

            if let Some(used) = Self::find(code.id).await?
                && let Some(connection_id) = used.connection_id
            {
                Connection::end(connection_id, "an authorization code was used twice").await?;
            }
            Ok(None)
        })
        .await
    }
}
