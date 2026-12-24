//! The Cloudflare API key and OAuth grant in one SQLite credential store.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{CloudflareCredentialStore, OAuthGrant, RefreshToken, SavedCredential};
use sqlx::SqlitePool;

/// Stores Cloudflare credentials while preserving the existing location of pasted keys.
#[derive(Debug)]
pub struct SqliteCredentialStore {
    pool: SqlitePool,
}

impl SqliteCredentialStore {
    /// Uses the server's database for atomic credential replacement.
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct GrantRow {
    access_token: String,
    refresh_token: String,
    expires_at: i64,
    obtained_at: i64,
    reconnect_needed: bool,
}

impl TryFrom<GrantRow> for OAuthGrant {
    type Error = DomainError;

    fn try_from(row: GrantRow) -> Result<Self, DomainError> {
        Ok(Self {
            access: ApiToken::from_grant(&row.access_token)?,
            refresh: RefreshToken::parse(&row.refresh_token)?,
            expires_at: from_millis(row.expires_at)?,
            obtained_at: from_millis(row.obtained_at)?,
            reconnect_needed: row.reconnect_needed,
        })
    }
}

#[async_trait]
impl CloudflareCredentialStore for SqliteCredentialStore {
    async fn load(&self) -> Result<SavedCredential, DomainError> {
        let mut transaction = self.pool.begin().await.map_err(db)?;
        let row = sqlx::query_as::<_, GrantRow>(
            "SELECT access_token, refresh_token, expires_at, obtained_at, reconnect_needed
             FROM cloudflare_oauth_grant WHERE id = 1",
        )
        .fetch_optional(&mut *transaction)
        .await;
        let saved = match row {
            Ok(Some(row)) => {
                OAuthGrant::try_from(row).map_or(SavedCredential::UnreadableOAuth, SavedCredential::OAuth)
            }
            Err(sqlx::Error::ColumnDecode { .. }) => SavedCredential::UnreadableOAuth,
            Err(error) => return Err(db(error)),
            Ok(None) => {
                let key: Option<String> = sqlx::query_scalar(
                    "SELECT token FROM certificates_dns_tokens WHERE provider = 'cloudflare'",
                )
                .fetch_optional(&mut *transaction)
                .await
                .map_err(db)?;
                match key {
                    Some(raw) => {
                        SavedCredential::ApiKey(ApiToken::parse(&raw).map_err(|_| db("invalid key"))?)
                    }
                    None => SavedCredential::None,
                }
            }
        };
        transaction.commit().await.map_err(db)?;
        Ok(saved)
    }

    async fn save_grant(&self, grant: &OAuthGrant) -> Result<(), DomainError> {
        let mut transaction = self.pool.begin().await.map_err(db)?;
        sqlx::query(
            "INSERT INTO cloudflare_oauth_grant (id, access_token, refresh_token, expires_at, obtained_at, reconnect_needed)
             VALUES (1, ?, ?, ?, ?, ?) ON CONFLICT (id) DO UPDATE SET access_token = excluded.access_token,
                refresh_token = excluded.refresh_token, expires_at = excluded.expires_at,
                obtained_at = excluded.obtained_at, reconnect_needed = excluded.reconnect_needed",
        )
        .bind(grant.access.expose())
        .bind(grant.refresh.expose())
        .bind(to_millis(grant.expires_at)?)
        .bind(to_millis(grant.obtained_at)?)
        .bind(grant.reconnect_needed)
        .execute(&mut *transaction).await.map_err(db)?;
        sqlx::query("DELETE FROM certificates_dns_tokens WHERE provider = 'cloudflare'")
            .execute(&mut *transaction)
            .await
            .map_err(db)?;
        transaction.commit().await.map_err(db)
    }

    async fn save_key(&self, key: &ApiToken) -> Result<(), DomainError> {
        let mut transaction = self.pool.begin().await.map_err(db)?;
        sqlx::query(
            "INSERT INTO certificates_dns_tokens (provider, token) VALUES ('cloudflare', ?)
             ON CONFLICT (provider) DO UPDATE SET token = excluded.token",
        )
        .bind(key.expose())
        .execute(&mut *transaction)
        .await
        .map_err(db)?;
        sqlx::query("DELETE FROM cloudflare_oauth_grant")
            .execute(&mut *transaction)
            .await
            .map_err(db)?;
        transaction.commit().await.map_err(db)
    }

    async fn clear_grant(&self) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM cloudflare_oauth_grant")
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn clear(&self) -> Result<(), DomainError> {
        let mut transaction = self.pool.begin().await.map_err(db)?;
        for forget in [
            "DELETE FROM cloudflare_oauth_grant",
            "DELETE FROM certificates_dns_tokens WHERE provider = 'cloudflare'",
        ] {
            sqlx::query(forget).execute(&mut *transaction).await.map_err(db)?;
        }
        transaction.commit().await.map_err(db)?;
        // The write-ahead log still holds the old pages; a reader can delay this, which is fine.
        let _ = sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)")
            .execute(&self.pool)
            .await;
        Ok(())
    }
}

fn to_millis(time: SystemTime) -> Result<i64, DomainError> {
    let nanos = match time.duration_since(UNIX_EPOCH) {
        Ok(duration) => i128::try_from(duration.as_nanos()).map_err(db)?,
        Err(earlier) => -i128::try_from(earlier.duration().as_nanos()).map_err(db)?,
    };
    i64::try_from(nanos.div_euclid(1_000_000)).map_err(db)
}

fn from_millis(time: i64) -> Result<SystemTime, DomainError> {
    let duration = Duration::from_millis(time.unsigned_abs());
    let result = if time < 0 {
        UNIX_EPOCH.checked_sub(duration)
    } else {
        UNIX_EPOCH.checked_add(duration)
    };
    result.ok_or_else(|| db("invalid timestamp"))
}

fn db(_: impl std::fmt::Display) -> DomainError {
    DomainError::external("Cloudflare credentials", "credential database operation failed")
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use lar_domain::cloudflare::CredentialKind;

    #[tokio::test]
    async fn unreadable_grant_rows_can_be_replaced_or_removed() {
        let pool = crate::db::memory().await.unwrap();
        let store = SqliteCredentialStore::new(pool.clone());
        let access = ApiToken::from_grant("fixture.access+/=").unwrap();
        let key = ApiToken::parse("synthetic-key-for-tests").unwrap();
        for contents in ["invalid bearer", "fixture.access+/="] {
            sqlx::query(
                "INSERT INTO cloudflare_oauth_grant (id, access_token, refresh_token, expires_at, obtained_at)
                 VALUES (1, ?, 'fixture-refresh', 3600000, 0)",
            )
            .bind(contents)
            .execute(&pool)
            .await
            .unwrap();
            if contents == access.expose() {
                sqlx::query("UPDATE cloudflare_oauth_grant SET obtained_at = 'not a timestamp'")
                    .execute(&pool)
                    .await
                    .unwrap();
            }
            assert!(matches!(
                store.load().await.unwrap(),
                SavedCredential::UnreadableOAuth
            ));
            store.save_key(&key).await.unwrap();
            assert!(matches!(store.load().await.unwrap(), SavedCredential::ApiKey(saved) if saved == key));
        }

        let grant = OAuthGrant {
            access,
            refresh: RefreshToken::parse("fixture-refresh").unwrap(),
            obtained_at: UNIX_EPOCH,
            expires_at: UNIX_EPOCH + Duration::from_secs(3600),
            reconnect_needed: false,
        };
        let corrupt = "UPDATE cloudflare_oauth_grant SET refresh_token = 'invalid refresh token'";
        store.save_grant(&grant).await.unwrap();
        sqlx::query(corrupt).execute(&pool).await.unwrap();
        assert!(matches!(
            store.load().await.unwrap(),
            SavedCredential::UnreadableOAuth
        ));
        store.save_grant(&grant).await.unwrap();
        assert!(
            matches!(store.load().await.unwrap(), SavedCredential::OAuth(saved) if saved.refresh == grant.refresh)
        );
        sqlx::query(corrupt).execute(&pool).await.unwrap();
        store.clear_grant().await.unwrap();
        assert!(matches!(store.load().await.unwrap(), SavedCredential::None));

        pool.close().await;
        assert!(store.load().await.is_err());
    }

    #[tokio::test]
    async fn replacing_either_type_is_atomic() {
        let pool = crate::db::memory().await.unwrap();
        let store = SqliteCredentialStore::new(pool.clone());
        let key = ApiToken::parse("synthetic-key-for-tests").unwrap();
        let grant = OAuthGrant {
            access: ApiToken::from_grant("fixture.access+/=").unwrap(),
            refresh: RefreshToken::parse("fixture-refresh").unwrap(),
            obtained_at: UNIX_EPOCH,
            expires_at: UNIX_EPOCH + Duration::from_secs(3600),
            reconnect_needed: true,
        };
        store.save_key(&key).await.unwrap();
        assert_eq!(store.load().await.unwrap().status().kind, CredentialKind::ApiKey);
        store.save_grant(&grant).await.unwrap();
        assert_eq!(store.load().await.unwrap().status().kind, CredentialKind::OAuth);
        assert!(store.load().await.unwrap().status().reconnect_needed);

        sqlx::query(
            "CREATE TRIGGER reject_grant_delete BEFORE DELETE ON cloudflare_oauth_grant
                     BEGIN SELECT RAISE(ABORT, 'fixture failure'); END",
        )
        .execute(&pool)
        .await
        .unwrap();
        assert!(store.save_key(&key).await.is_err());
        let keys: i64 = sqlx::query_scalar("SELECT count(*) FROM certificates_dns_tokens")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(keys, 0);
        sqlx::query("DROP TRIGGER reject_grant_delete")
            .execute(&pool)
            .await
            .unwrap();
        store.save_key(&key).await.unwrap();
        let grants: i64 = sqlx::query_scalar("SELECT count(*) FROM cloudflare_oauth_grant")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert_eq!(grants, 0);
        store.clear_grant().await.unwrap();
        assert_eq!(store.load().await.unwrap().status().kind, CredentialKind::ApiKey);
        store.clear().await.unwrap();
        assert_eq!(store.load().await.unwrap().status().kind, CredentialKind::None);
    }
}
