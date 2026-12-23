//! SQLite adapter for the Let's Encrypt domain setup and the DNS provider token.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::certificates::{AcmeSettings, AcmeSettingsStore, ApiToken, ChallengeMethod};
use lar_domain::cloudflare::CloudflareCredential;
use lar_domain::gateway::Hostname;
use sqlx::SqlitePool;

/// Domain settings in `certificates_acme` and the Cloudflare token in `certificates_dns_tokens`.
#[derive(Debug, Clone)]
pub struct SqliteAcmeSettings {
    pool: SqlitePool,
}

impl SqliteAcmeSettings {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[derive(sqlx::FromRow)]
struct Row {
    domain: String,
    email: Option<String>,
    staging: bool,
    method: String,
}

#[async_trait]
impl AcmeSettingsStore for SqliteAcmeSettings {
    async fn load(&self) -> Result<Option<AcmeSettings>, DomainError> {
        let Some(row) = sqlx::query_as::<_, Row>(
            "SELECT domain, email, staging, method FROM certificates_acme WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        else {
            return Ok(None);
        };
        let stored = |e: DomainError| DomainError::external("stored domain settings", e);
        let method = if row.method == "dns01" {
            ChallengeMethod::Dns01
        } else {
            ChallengeMethod::Http01
        };
        let domain = Hostname::parse(&row.domain).map_err(stored)?;
        AcmeSettings::new(domain, row.email.as_deref().unwrap_or(""), row.staging, method)
            .map(Some)
            .map_err(stored)
    }

    async fn save(&self, s: &AcmeSettings) -> Result<(), DomainError> {
        let method = match s.method {
            ChallengeMethod::Http01 => "http01",
            ChallengeMethod::Dns01 => "dns01",
        };
        sqlx::query(
            "INSERT INTO certificates_acme (id, domain, email, staging, method) VALUES (1, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET domain = excluded.domain, email = excluded.email,
                staging = excluded.staging, method = excluded.method",
        )
        .bind(s.domain.as_str())
        .bind(&s.email)
        .bind(s.staging)
        .bind(method)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn load_cloudflare_token(&self) -> Result<Option<ApiToken>, DomainError> {
        let token: Option<String> =
            sqlx::query_scalar("SELECT token FROM certificates_dns_tokens WHERE provider = 'cloudflare'")
                .fetch_optional(&self.pool)
                .await
                .map_err(db)?;
        token
            .map(|t| ApiToken::parse(&t).map_err(|e| DomainError::external("stored token", e)))
            .transpose()
    }

    async fn save_cloudflare_token(&self, token: &ApiToken) -> Result<(), DomainError> {
        sqlx::query(
            "INSERT INTO certificates_dns_tokens (provider, token) VALUES ('cloudflare', ?)
             ON CONFLICT (provider) DO UPDATE SET token = excluded.token",
        )
        .bind(token.expose())
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[async_trait]
impl CloudflareCredential for SqliteAcmeSettings {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        self.load_cloudflare_token().await
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use crate::db;

    #[tokio::test]
    async fn settings_and_token_round_trip() {
        let store = SqliteAcmeSettings::new(db::memory().await.unwrap());
        assert!(store.load().await.unwrap().is_none());
        assert!(store.load_cloudflare_token().await.unwrap().is_none());

        let domain = Hostname::parse("home.example.com").unwrap();
        let first =
            AcmeSettings::new(domain.clone(), "me@example.com", true, ChallengeMethod::Http01).unwrap();
        store.save(&first).await.unwrap();
        let second = AcmeSettings::new(domain, "", false, ChallengeMethod::Dns01).unwrap();
        store.save(&second).await.unwrap();
        assert_eq!(store.load().await.unwrap(), Some(second));

        let token = ApiToken::parse("abcdefghijklmnopqrstuvwxyz").unwrap();
        store.save_cloudflare_token(&token).await.unwrap();
        store.save_cloudflare_token(&token).await.unwrap();
        assert_eq!(store.load_cloudflare_token().await.unwrap(), Some(token));
    }
}
