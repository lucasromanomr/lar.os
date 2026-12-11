use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::{Credentials, Role, User, UserRepository, Username};
use sqlx::SqlitePool;

/// Accounts in the `auth_users` table.
#[derive(Debug, Clone)]
pub struct SqliteUserRepository {
    pool: SqlitePool,
}

impl SqliteUserRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct UserRow {
    id: i64,
    username: String,
    password_hash: String,
    role: String,
}

impl UserRow {
    fn into_credentials(self) -> Result<Credentials, DomainError> {
        let username =
            Username::parse(&self.username).map_err(|e| DomainError::external("stored username", e))?;
        let role = Role::parse(&self.role).map_err(|e| DomainError::external("stored role", e))?;
        Ok(Credentials {
            user: User {
                id: self.id,
                username,
                role,
            },
            password_hash: self.password_hash,
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

#[async_trait]
impl UserRepository for SqliteUserRepository {
    async fn any_exists(&self) -> Result<bool, DomainError> {
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM auth_users)")
            .fetch_one(&self.pool)
            .await
            .map_err(db)
    }

    async fn create_first(&self, username: &Username, password_hash: &str) -> Result<User, DomainError> {
        // One statement, so the check and the insert cannot be split by another request.
        let id: Option<i64> = sqlx::query_scalar(
            "INSERT INTO auth_users (username, password_hash)
             SELECT ?, ? WHERE NOT EXISTS (SELECT 1 FROM auth_users)
             RETURNING id",
        )
        .bind(username.as_str())
        .bind(password_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?;
        let id = id.ok_or_else(|| DomainError::Conflict("the server is already set up".into()))?;
        Ok(User {
            id,
            username: username.clone(),
            // The first account always runs the server.
            role: Role::Admin,
        })
    }

    async fn find_credentials(&self, username: &Username) -> Result<Option<Credentials>, DomainError> {
        sqlx::query_as::<_, UserRow>(
            "SELECT id, username, password_hash, role FROM auth_users WHERE username = ?",
        )
        .bind(username.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .map(UserRow::into_credentials)
        .transpose()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(s: &str) -> Username {
        Username::parse(s).unwrap()
    }

    #[tokio::test]
    async fn first_user_only_once() {
        let repo = SqliteUserRepository::new(crate::db::memory().await.unwrap());
        assert!(!repo.any_exists().await.unwrap());
        let user = repo.create_first(&name("lucas"), "h1").await.unwrap();
        assert!(repo.any_exists().await.unwrap());
        let err = repo.create_first(&name("other"), "h2").await.unwrap_err();
        assert!(matches!(err, DomainError::Conflict(_)));

        let found = repo.find_credentials(&name("lucas")).await.unwrap().unwrap();
        assert_eq!(found.user, user);
        assert_eq!(found.password_hash, "h1");
        assert!(repo.find_credentials(&name("other")).await.unwrap().is_none());
    }
}
