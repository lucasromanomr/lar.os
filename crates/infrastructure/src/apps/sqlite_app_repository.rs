use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppRecord, AppRepository, InstallStatus};
use sqlx::SqlitePool;

/// Installed apps in the `apps_installed` table.
#[derive(Debug, Clone)]
pub struct SqliteAppRepository {
    pool: SqlitePool,
}

impl SqliteAppRepository {
    pub fn new(pool: SqlitePool) -> Self {
        Self { pool }
    }
}

#[derive(sqlx::FromRow)]
struct AppRow {
    id: String,
    name: String,
    icon: String,
    web_port: Option<i64>,
    web_path: String,
    version: String,
    status: String,
    message: Option<String>,
}

impl AppRow {
    fn into_record(self) -> Result<AppRecord, DomainError> {
        let status = match self.status.as_str() {
            "pulling" => InstallStatus::Pulling,
            "starting" => InstallStatus::Starting,
            "ready" => InstallStatus::Ready,
            _ => InstallStatus::Failed(self.message.unwrap_or_default()),
        };
        Ok(AppRecord {
            id: AppId::parse(&self.id).map_err(|e| DomainError::external("stored app id", e))?,
            name: self.name,
            icon: self.icon,
            web_port: self.web_port.and_then(|p| u16::try_from(p).ok()),
            web_path: self.web_path,
            version: self.version,
            status,
        })
    }
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn message(status: &InstallStatus) -> Option<&str> {
    match status {
        InstallStatus::Failed(reason) => Some(reason),
        _ => None,
    }
}

#[async_trait]
impl AppRepository for SqliteAppRepository {
    async fn list(&self) -> Result<Vec<AppRecord>, DomainError> {
        sqlx::query_as::<_, AppRow>("SELECT id, name, icon, web_port, web_path, version, status, message FROM apps_installed ORDER BY id")
            .fetch_all(&self.pool)
            .await
            .map_err(db)?
            .into_iter()
            .map(AppRow::into_record)
            .collect()
    }

    async fn get(&self, id: &AppId) -> Result<Option<AppRecord>, DomainError> {
        sqlx::query_as::<_, AppRow>("SELECT id, name, icon, web_port, web_path, version, status, message FROM apps_installed WHERE id = ?")
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await
            .map_err(db)?
            .map(AppRow::into_record)
            .transpose()
    }

    async fn claim(&self, r: &AppRecord) -> Result<(), DomainError> {
        // One statement: a second install of the same app cannot slip in between check and write.
        let done = sqlx::query(
            "INSERT INTO apps_installed (id, name, icon, web_port, web_path, version, status, message)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT (id) DO UPDATE SET
                name = excluded.name, icon = excluded.icon, web_port = excluded.web_port,
                web_path = excluded.web_path, version = excluded.version,
                status = excluded.status, message = excluded.message
             WHERE apps_installed.status = 'failed'",
        )
        .bind(r.id.as_str())
        .bind(&r.name)
        .bind(&r.icon)
        .bind(r.web_port.map(i64::from))
        .bind(&r.web_path)
        .bind(&r.version)
        .bind(r.status.as_str())
        .bind(message(&r.status))
        .execute(&self.pool)
        .await
        .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::Conflict(format!("{} is already installed", r.name)));
        }
        Ok(())
    }

    async fn set_status(&self, id: &AppId, status: &InstallStatus) -> Result<(), DomainError> {
        let done = sqlx::query("UPDATE apps_installed SET status = ?, message = ? WHERE id = ?")
            .bind(status.as_str())
            .bind(message(status))
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        if done.rows_affected() == 0 {
            return Err(DomainError::NotFound(format!("app \"{id}\"")));
        }
        Ok(())
    }

    async fn delete(&self, id: &AppId) -> Result<(), DomainError> {
        sqlx::query("DELETE FROM apps_installed WHERE id = ?")
            .bind(id.as_str())
            .execute(&self.pool)
            .await
            .map_err(db)?;
        Ok(())
    }

    async fn fail_unfinished(&self) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE apps_installed SET status = 'failed', message = 'stopped by a server restart'
             WHERE status IN ('pulling', 'starting')",
        )
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    fn record(id: &str, status: InstallStatus) -> AppRecord {
        AppRecord {
            id: AppId::parse(id).unwrap(),
            name: "Adminer".into(),
            icon: "https://example.com/i.svg".into(),
            web_port: Some(8080),
            web_path: "/".into(),
            version: "5.4.2".into(),
            status,
        }
    }

    async fn repo() -> SqliteAppRepository {
        SqliteAppRepository::new(crate::db::memory().await.unwrap())
    }

    #[tokio::test]
    async fn claim_get_list_and_delete() {
        let repo = repo().await;
        let id = AppId::parse("adminer").unwrap();
        assert_eq!(repo.get(&id).await.unwrap(), None);
        repo.claim(&record("adminer", InstallStatus::Pulling))
            .await
            .unwrap();
        assert_eq!(
            repo.get(&id).await.unwrap(),
            Some(record("adminer", InstallStatus::Pulling))
        );
        assert_eq!(repo.list().await.unwrap().len(), 1);
        repo.delete(&id).await.unwrap();
        assert!(repo.list().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn claim_conflicts_unless_the_last_install_failed() {
        let repo = repo().await;
        let id = AppId::parse("adminer").unwrap();
        repo.claim(&record("adminer", InstallStatus::Pulling))
            .await
            .unwrap();
        let again = repo.claim(&record("adminer", InstallStatus::Pulling)).await;
        assert!(matches!(again, Err(DomainError::Conflict(_))));

        repo.set_status(&id, &InstallStatus::Failed("no space".into()))
            .await
            .unwrap();
        assert_eq!(
            repo.get(&id).await.unwrap().unwrap().status,
            InstallStatus::Failed("no space".into())
        );
        repo.claim(&record("adminer", InstallStatus::Pulling))
            .await
            .unwrap();
        assert_eq!(
            repo.get(&id).await.unwrap().unwrap().status,
            InstallStatus::Pulling
        );
    }

    #[tokio::test]
    async fn set_status_of_unknown_app_is_not_found() {
        let id = AppId::parse("ghost").unwrap();
        let err = repo().await.set_status(&id, &InstallStatus::Ready).await;
        assert!(matches!(err, Err(DomainError::NotFound(_))));
    }

    #[tokio::test]
    async fn restart_fails_unfinished_work() {
        let repo = repo().await;
        repo.claim(&record("a", InstallStatus::Starting)).await.unwrap();
        repo.claim(&record("b", InstallStatus::Ready)).await.unwrap();
        repo.fail_unfinished().await.unwrap();
        let statuses: Vec<_> = repo.list().await.unwrap().into_iter().map(|r| r.status).collect();
        assert_eq!(
            statuses,
            [
                InstallStatus::Failed("stopped by a server restart".into()),
                InstallStatus::Ready
            ]
        );
    }
}
