use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::sqlite_dependencies;
use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{
    AppDependency, AppId, AppRepository, AppSource, DependencyGraph, InstalledApp, WebScheme,
};
use lar_domain::store::LocalizedText;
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
    icon: Option<String>,
    web_port: Option<i64>,
    web_path: String,
    web_scheme: String,
    source_kind: String,
    source_ref: Option<String>,
    version: Option<String>,
    installed_at: i64,
    notes_en: Option<String>,
    notes_pt_br: Option<String>,
}

impl AppRow {
    fn into_app(self) -> Result<InstalledApp, DomainError> {
        let bad = |what: &str| DomainError::external("stored app", format!("{what} of {}", self.id));
        let source = match (self.source_kind.as_str(), self.source_ref.clone()) {
            ("store", Some(store_id)) => AppSource::Store { store_id },
            ("custom", _) => AppSource::Custom,
            ("imported", Some(from)) => AppSource::Imported { from },
            _ => return Err(bad("source")),
        };
        let web_port = self
            .web_port
            .map(u16::try_from)
            .transpose()
            .map_err(|_| bad("web port"))?;
        Ok(InstalledApp {
            id: AppId::parse(&self.id).map_err(|_| bad("id"))?,
            name: self.name,
            icon: self.icon,
            web_port,
            web_path: self.web_path,
            web_scheme: WebScheme::parse(&self.web_scheme).map_err(|_| bad("web scheme"))?,
            source,
            version: self.version,
            installed_at: UNIX_EPOCH + Duration::from_secs(self.installed_at.max(0).unsigned_abs()),
            notes: LocalizedText::new(self.notes_en.unwrap_or_default(), self.notes_pt_br),
        })
    }
}

fn source_columns(source: &AppSource) -> (&'static str, Option<&str>) {
    match source {
        AppSource::Store { store_id } => ("store", Some(store_id)),
        AppSource::Custom => ("custom", None),
        AppSource::Imported { from } => ("imported", Some(from)),
    }
}

fn unix_seconds(t: SystemTime) -> i64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

// A macro, not a const, so `concat!` keeps every query a static string.
macro_rules! columns {
    () => {
        "id, name, icon, web_port, web_path, web_scheme, source_kind, source_ref, version, installed_at, notes_en, notes_pt_br"
    };
}

/// Loads installed apps on the caller's SQLite snapshot.
pub(crate) async fn list_on(conn: &mut sqlx::SqliteConnection) -> Result<Vec<InstalledApp>, DomainError> {
    sqlx::query_as::<_, AppRow>(concat!(
        "SELECT ",
        columns!(),
        " FROM apps_installed ORDER BY name COLLATE NOCASE, id"
    ))
    .fetch_all(conn)
    .await
    .map_err(db)?
    .into_iter()
    .map(AppRow::into_app)
    .collect()
}

#[async_trait]
impl AppRepository for SqliteAppRepository {
    async fn list(&self) -> Result<Vec<InstalledApp>, DomainError> {
        list_on(&mut *self.pool.acquire().await.map_err(db)?).await
    }

    async fn get(&self, id: &AppId) -> Result<Option<InstalledApp>, DomainError> {
        sqlx::query_as::<_, AppRow>(concat!(
            "SELECT ",
            columns!(),
            " FROM apps_installed WHERE id = ?"
        ))
        .bind(id.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(db)?
        .map(AppRow::into_app)
        .transpose()
    }

    async fn save(&self, app: &InstalledApp) -> Result<(), DomainError> {
        let (kind, reference) = source_columns(&app.source);
        sqlx::query(concat!(
            "INSERT INTO apps_installed (",
            columns!(),
            ") VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(id) DO UPDATE SET name = excluded.name, icon = excluded.icon,
                 web_port = excluded.web_port, web_path = excluded.web_path, web_scheme = excluded.web_scheme,
                 source_kind = excluded.source_kind, source_ref = excluded.source_ref, version = excluded.version,
                 installed_at = excluded.installed_at, notes_en = excluded.notes_en, notes_pt_br = excluded.notes_pt_br"
        ))
        .bind(app.id.as_str())
        .bind(&app.name)
        .bind(&app.icon)
        .bind(app.web_port.map(i64::from))
        .bind(&app.web_path)
        .bind(app.web_scheme.as_str())
        .bind(kind)
        .bind(reference)
        .bind(&app.version)
        .bind(unix_seconds(app.installed_at))
        .bind(Some(&app.notes.en).filter(|n| !n.is_empty()))
        .bind(&app.notes.pt_br)
        .execute(&self.pool)
        .await
        .map_err(db)?;
        Ok(())
    }

    async fn delete(&self, id: &AppId) -> Result<bool, DomainError> {
        sqlite_dependencies::delete_app(&self.pool, id).await
    }

    async fn dependencies(&self) -> Result<DependencyGraph, DomainError> {
        sqlite_dependencies::snapshot(&self.pool).await
    }

    async fn set_dependencies(&self, owner: &AppId, links: &[AppDependency]) -> Result<(), DomainError> {
        sqlite_dependencies::replace(&self.pool, owner, links).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    fn app(id: &str, name: &str, source: AppSource) -> InstalledApp {
        InstalledApp {
            id: AppId::parse(id).unwrap(),
            name: name.into(),
            icon: Some("https://example.com/i.png".into()),
            web_port: Some(8096),
            web_path: "/web".into(),
            web_scheme: WebScheme::Https,
            source,
            version: Some("10.9".into()),
            installed_at: UNIX_EPOCH + Duration::from_secs(1_765_000_000),
            notes: LocalizedText::default(),
        }
    }

    #[tokio::test]
    async fn round_trips_every_source() {
        let repo = SqliteAppRepository::new(db::memory().await.unwrap());
        let with_notes = InstalledApp {
            notes: LocalizedText::new("Password: `casaos`", Some("Senha: `casaos`".into())),
            ..app(
                "jellyfin",
                "Jellyfin",
                AppSource::Store {
                    store_id: "jellyfin".into(),
                },
            )
        };
        let apps = [
            with_notes,
            app("blog", "blog", AppSource::Custom),
            app(
                "immich",
                "Immich",
                AppSource::Imported {
                    from: "homeio".into(),
                },
            ),
        ];
        for a in &apps {
            repo.save(a).await.unwrap();
        }
        let listed = repo.list().await.unwrap();
        let names: Vec<_> = listed.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["blog", "Immich", "Jellyfin"]);
        for a in &apps {
            assert_eq!(repo.get(&a.id).await.unwrap().as_ref(), Some(a));
        }
    }

    #[tokio::test]
    async fn save_replaces_and_delete_reports() {
        let repo = SqliteAppRepository::new(db::memory().await.unwrap());
        let mut a = app("blog", "blog", AppSource::Custom);
        repo.save(&a).await.unwrap();
        a.version = Some("2".into());
        a.web_port = None;
        a.web_scheme = WebScheme::Http;
        repo.save(&a).await.unwrap();
        assert_eq!(repo.list().await.unwrap(), [a.clone()]);
        assert!(repo.delete(&a.id).await.unwrap());
        assert!(!repo.delete(&a.id).await.unwrap());
        assert_eq!(repo.get(&a.id).await.unwrap(), None);
    }

    #[tokio::test]
    async fn links_are_atomic_and_uninstall_revokes_consent() {
        let repo = SqliteAppRepository::new(db::memory().await.unwrap());
        let owner = app("web", "Web", AppSource::Custom);
        let db = app("db", "Database", AppSource::Custom);
        repo.save(&owner).await.unwrap();
        let edge = AppDependency {
            id: db.id.clone(),
            required: true,
            approved: true,
        };
        assert!(
            repo.set_dependencies(&owner.id, std::slice::from_ref(&edge))
                .await
                .is_err()
        );
        repo.save(&db).await.unwrap();
        repo.set_dependencies(&owner.id, &[edge]).await.unwrap();
        repo.save(&db).await.unwrap();
        let cycle = AppDependency {
            id: owner.id.clone(),
            required: false,
            approved: false,
        };
        assert!(repo.set_dependencies(&db.id, &[cycle]).await.is_err());
        let graph = repo.dependencies().await.unwrap();
        assert!(!graph.0.contains_key(&db.id));
        assert_eq!(graph.startup(&owner.id).unwrap(), std::slice::from_ref(&db.id));
        repo.delete(&db.id).await.unwrap();
        repo.save(&db).await.unwrap();
        assert!(repo.dependencies().await.unwrap().startup(&owner.id).is_err());
        repo.delete(&owner.id).await.unwrap();
        assert!(repo.dependencies().await.unwrap().0.is_empty());
    }
}
