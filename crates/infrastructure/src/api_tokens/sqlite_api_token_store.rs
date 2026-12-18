use std::time::{Duration, SystemTime};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::api_tokens::{
    ApiToken, ApiTokenGrant, ApiTokenName, ApiTokenOptions, ApiTokenScope, ApiTokenSecret, ApiTokenStore,
    NewApiToken,
};
use lar_domain::auth::{Role, User, Username};
use sqlx::SqlitePool;

use crate::auth::sqlite_session_store::unix;

/// Seconds between two writes of `last_used_at` for the same token, so a chatty agent
/// does not write to the SD card on every request.
const USE_WRITE_EVERY: i64 = 60;

/// Tokens in the `api_tokens` table, found by the SHA-256 of the secret.
#[derive(Debug, Clone)]
pub struct SqliteApiTokenStore {
    pool: SqlitePool,
}

impl SqliteApiTokenStore {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: i64,
    name: String,
    scope: String,
    simulate: bool,
    confirm_all: bool,
    skip_approval: bool,
    hint: String,
    created_at: i64,
    expires_at: Option<i64>,
    last_used_at: Option<i64>,
}

impl TryFrom<Row> for ApiToken {
    type Error = DomainError;

    fn try_from(row: Row) -> Result<Self, DomainError> {
        Ok(Self {
            id: row.id,
            name: ApiTokenName::parse(&row.name)
                .map_err(|e| DomainError::external("stored token name", e))?,
            scope: ApiTokenScope::parse(&row.scope)
                .map_err(|e| DomainError::external("stored token scope", e))?,
            options: ApiTokenOptions {
                simulate: row.simulate,
                confirm_all: row.confirm_all,
                skip_approval: row.skip_approval,
            },
            hint: row.hint,
            created_at: time(row.created_at),
            expires_at: row.expires_at.map(time),
            last_used_at: row.last_used_at.map(time),
        })
    }
}

fn time(secs: i64) -> SystemTime {
    SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(secs).unwrap_or(0))
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

/// The columns of [`Row`], as a literal so queries stay `&'static str`.
macro_rules! columns {
    () => {
        "id, name, scope, simulate, confirm_all, skip_approval, hint, created_at, expires_at, last_used_at"
    };
}

#[async_trait]
impl ApiTokenStore for SqliteApiTokenStore {
    async fn create(&self, new: NewApiToken, limit: usize) -> Result<ApiToken, DomainError> {
        let limit = i64::try_from(limit).unwrap_or(i64::MAX);
        // The count and the insert are one statement, so two requests cannot both pass the limit.
        let row: Option<Row> = sqlx::query_as(concat!(
            "INSERT INTO api_tokens
                 (user_id, name, scope, secret_hash, hint, created_at, expires_at, simulate, confirm_all, skip_approval)
             SELECT ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?9, ?10, ?11
             WHERE (SELECT count(*) FROM api_tokens WHERE user_id = ?1) < ?8
             RETURNING ",
            columns!()
        ))
        .bind(new.user_id)
        .bind(new.name.as_str())
        .bind(new.scope.as_str())
        .bind(new.secret.digest().as_slice())
        .bind(new.secret.hint())
        .bind(unix(new.created_at))
        .bind(new.expires_at.map(unix))
        .bind(limit)
        .bind(new.options.simulate)
        .bind(new.options.confirm_all)
        .bind(new.options.skip_approval)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let row = row.ok_or_else(|| {
            DomainError::conflict(
                "api_tokens_limit",
                "this account already has the most tokens allowed",
            )
            .with("max", limit)
        })?;
        row.try_into()
    }

    async fn list(&self, user_id: i64) -> Result<Vec<ApiToken>, DomainError> {
        let rows: Vec<Row> = sqlx::query_as(concat!(
            "SELECT ",
            columns!(),
            " FROM api_tokens WHERE user_id = ? ORDER BY id DESC"
        ))
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(db)?;
        rows.into_iter().map(ApiToken::try_from).collect()
    }

    async fn set_options(
        &self,
        user_id: i64,
        id: i64,
        options: ApiTokenOptions,
    ) -> Result<ApiToken, DomainError> {
        let row: Option<Row> = sqlx::query_as(concat!(
            "UPDATE api_tokens SET simulate = ?, confirm_all = ?, skip_approval = ? WHERE id = ? AND user_id = ? RETURNING ",
            columns!()
        ))
        .bind(options.simulate)
        .bind(options.confirm_all)
        .bind(options.skip_approval)
        .bind(id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        row.ok_or_else(|| DomainError::NotFound("API token".into()))?
            .try_into()
    }

    async fn revoke(&self, user_id: i64, id: i64) -> Result<(), DomainError> {
        let done = sqlx::query("DELETE FROM api_tokens WHERE id = ? AND user_id = ?")
            .bind(id)
            .bind(user_id)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound("API token".into()));
        }
        Ok(())
    }

    async fn authenticate(
        &self,
        secret: &ApiTokenSecret,
        now: SystemTime,
    ) -> Result<Option<(User, ApiTokenGrant)>, DomainError> {
        let now = unix(now);
        let row: Option<(i64, String, String, i64, String, bool, bool, bool)> = sqlx::query_as(
            "SELECT u.id, u.username, u.role, t.id, t.scope, t.simulate, t.confirm_all, t.skip_approval FROM api_tokens t
             JOIN auth_users u ON u.id = t.user_id
             WHERE t.secret_hash = ? AND (t.expires_at IS NULL OR t.expires_at > ?)",
        )
        .bind(secret.digest().as_slice())
        .bind(now)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let Some((user_id, username, role, token_id, scope, simulate, confirm_all, skip_approval)) = row
        else {
            return Ok(None);
        };
        sqlx::query(
            "UPDATE api_tokens SET last_used_at = ?1
             WHERE id = ?2 AND (last_used_at IS NULL OR last_used_at <= ?1 - ?3)",
        )
        .bind(now)
        .bind(token_id)
        .bind(USE_WRITE_EVERY)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        let user = User {
            id: user_id,
            username: Username::parse(&username).map_err(|e| DomainError::external("stored username", e))?,
            role: Role::parse(&role).map_err(|e| DomainError::external("stored role", e))?,
        };
        let grant = ApiTokenGrant {
            token_id,
            options: ApiTokenOptions {
                simulate,
                confirm_all,
                skip_approval,
            },
            scope: ApiTokenScope::parse(&scope)
                .map_err(|e| DomainError::external("stored token scope", e))?,
        };
        Ok(Some((user, grant)))
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::auth::UserRepository;

    use super::*;
    use crate::auth::SqliteUserRepository;

    const DAY: Duration = Duration::from_secs(86_400);

    async fn store() -> (SqliteApiTokenStore, i64, SqlitePool) {
        let pool = crate::db::memory().await.unwrap();
        let user = SqliteUserRepository::new(pool.clone())
            .create_first(&Username::parse("lucas").unwrap(), "h")
            .await
            .unwrap();
        (SqliteApiTokenStore::new(pool.clone()), user.id, pool)
    }

    fn new(user_id: i64, byte: u8, expires_at: Option<SystemTime>) -> NewApiToken {
        NewApiToken {
            user_id,
            name: ApiTokenName::parse("Claude").unwrap(),
            scope: ApiTokenScope::Act,
            options: ApiTokenOptions::default(),
            secret: ApiTokenSecret::from_bytes([byte; 32]),
            created_at: now(),
            expires_at,
        }
    }

    fn now() -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000)
    }

    #[tokio::test]
    async fn a_saved_token_signs_in_until_it_expires() {
        let (store, user, _) = store().await;
        let made = store.create(new(user, 1, Some(now() + DAY)), 5).await.unwrap();
        assert_eq!(made.hint, ApiTokenSecret::from_bytes([1; 32]).hint());
        let secret = ApiTokenSecret::from_bytes([1; 32]);
        let (who, grant) = store.authenticate(&secret, now()).await.unwrap().unwrap();
        assert_eq!((who.id, who.role, grant.token_id), (user, Role::Admin, made.id));
        assert_eq!(store.list(user).await.unwrap()[0].last_used_at, Some(now()));
        assert!(store.authenticate(&secret, now() + DAY).await.unwrap().is_none());
        let other = ApiTokenSecret::from_bytes([2; 32]);
        assert!(store.authenticate(&other, now()).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn keeps_the_limit_and_revokes_only_own_tokens() {
        let (store, user, _) = store().await;
        store.create(new(user, 1, None), 2).await.unwrap();
        let second = store.create(new(user, 2, None), 2).await.unwrap();
        let err = store.create(new(user, 3, None), 2).await.unwrap_err();
        assert_eq!(err.code(), Some("api_tokens_limit"));
        assert!(matches!(
            store.revoke(user + 1, second.id).await,
            Err(DomainError::NotFound(_))
        ));
        store.revoke(user, second.id).await.unwrap();
        let ids: Vec<i64> = store.list(user).await.unwrap().iter().map(|t| t.id).collect();
        assert_eq!(ids.len(), 1);
    }

    #[tokio::test]
    async fn options_reach_the_grant() {
        let (store, user, _) = store().await;
        let made = store.create(new(user, 1, None), 5).await.unwrap();
        let options = ApiTokenOptions {
            simulate: true,
            confirm_all: true,
            skip_approval: true,
        };
        assert_eq!(
            store.set_options(user, made.id, options).await.unwrap().options,
            options
        );
        assert!(store.set_options(user + 1, made.id, options).await.is_err());
        let secret = ApiTokenSecret::from_bytes([1; 32]);
        let (_, grant) = store.authenticate(&secret, now()).await.unwrap().unwrap();
        assert_eq!(grant.options, options);
    }

    #[tokio::test]
    async fn tokens_go_with_their_account() {
        let (store, user, pool) = store().await;
        store.create(new(user, 1, None), 5).await.unwrap();
        sqlx::query("DELETE FROM auth_users WHERE id = ?")
            .bind(user)
            .execute(&pool)
            .await
            .unwrap();
        assert!(store.list(user).await.unwrap().is_empty());
    }
}
