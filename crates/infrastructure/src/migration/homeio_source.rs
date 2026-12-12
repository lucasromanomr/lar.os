use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::str::FromStr;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use lar_domain::migration::{
    Leftover, LeftoverKind, MigrationSource, Snapshot, SourceAccount, SourceApp, SourceKind, SourceLink,
    SourceMount, SourceShare,
};
use sqlx::postgres::{PgConnectOptions, PgConnection};
use sqlx::{ConnectOptions as _, Connection as _};

use super::{homeio_compose, homeio_env, homeio_features, homeio_password};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
/// Postgres SQLSTATE for a table that does not exist.
const UNDEFINED_TABLE: &str = "42P01";
/// Postgres SQLSTATE for a column that does not exist.
const UNDEFINED_COLUMN: &str = "42703";
const DEFAULT_STACKS_ROOT: &str = "/var/lib/home-server/stacks";
const DEFAULT_FILES_ROOT: &str = "/DATA";

/// Reads an existing native installation: its `.env`, its Postgres database (read-only
/// session) and the compose files of its apps.
#[derive(Debug, Clone)]
pub struct HomeioSource {
    env_file: PathBuf,
}

impl HomeioSource {
    /// `env_file` is the install's `.env`, `/opt/home-server/.env` by default.
    pub fn new(env_file: impl Into<PathBuf>) -> Self {
        Self {
            env_file: env_file.into(),
        }
    }

    async fn connect(&self, env: &HashMap<String, String>) -> Result<PgConnection, DomainError> {
        let url = env.get("DATABASE_URL").ok_or_else(|| DomainError::Read {
            what: "migration source settings",
            reason: "DATABASE_URL is missing".into(),
        })?;
        let options = PgConnectOptions::from_str(url)
            .map_err(|e| DomainError::external("migration source database", e))?
            // Every statement of this session is refused if it tries to write.
            .options([("default_transaction_read_only", "on")])
            .disable_statement_logging();
        tokio::time::timeout(CONNECT_TIMEOUT, options.connect())
            .await
            .map_err(|_| DomainError::Unavailable("migration source database"))?
            .map_err(|e| DomainError::external("migration source database", e))
    }
}

#[async_trait]
impl MigrationSource for HomeioSource {
    fn kind(&self) -> SourceKind {
        SourceKind::Homeio
    }

    async fn read(&self) -> Result<Snapshot, DomainError> {
        let text = match tokio::fs::read_to_string(&self.env_file).await {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(DomainError::Unavailable("the previous installation"));
            }
            Err(e) => {
                return Err(DomainError::Read {
                    what: "migration source settings",
                    reason: e.to_string(),
                });
            }
        };
        let env = homeio_env::parse(&text);
        let stacks_root = env
            .get("STORE_STACKS_ROOT")
            .map_or(DEFAULT_STACKS_ROOT, String::as_str);
        let mut db = self.connect(&env).await?;
        let store_url = env.get("STORE_TEMPLATE_URL").map(String::as_str);
        let files_root = env.get("FILES_ROOT").map_or(DEFAULT_FILES_ROOT, String::as_str);
        let snapshot = read_snapshot(&mut db, Path::new(stacks_root), Path::new(files_root), store_url).await;
        let _ = db.close().await;
        snapshot
    }
}

#[derive(sqlx::FromRow)]
struct UserRow {
    username: String,
    password_hash: String,
    totp_enabled: bool,
}

#[derive(sqlx::FromRow)]
struct AppRow {
    app_id: String,
    template_name: String,
    stack_name: String,
    compose_path: String,
    web_ui_port: Option<i32>,
    display_name: Option<String>,
    icon_url: Option<String>,
    env_json: Option<String>,
    custom_name: Option<String>,
    custom_compose: Option<String>,
}

async fn read_snapshot(
    db: &mut PgConnection,
    stacks_root: &Path,
    files_root: &Path,
    store_url: Option<&str>,
) -> Result<Snapshot, DomainError> {
    let users: Vec<UserRow> =
        sqlx::query_as("SELECT username, password_hash, totp_enabled FROM users ORDER BY created_at")
            .fetch_all(&mut *db)
            .await
            .map_err(failed)?;
    let apps: Vec<AppRow> = sqlx::query_as(
        "SELECT s.app_id, s.template_name, s.stack_name, s.compose_path, s.web_ui_port, \
                s.display_name, s.icon_url, s.env_json::text AS env_json, \
                c.name AS custom_name, c.compose_content AS custom_compose \
         FROM app_stacks s LEFT JOIN custom_store_apps c ON c.app_id = s.app_id \
         WHERE s.status <> 'not_installed' ORDER BY s.app_id",
    )
    .fetch_all(&mut *db)
    .await
    .map_err(failed)?;
    let loose_containers: Vec<String> =
        sqlx::query_scalar("SELECT container_name FROM container_customizations ORDER BY 1")
            .fetch_all(&mut *db)
            .await
            .map_err(failed)?;
    let links: Vec<(String, String)> =
        sqlx::query_as("SELECT name, url FROM desktop_links ORDER BY created_at")
            .fetch_all(&mut *db)
            .await
            .map_err(failed)?;
    let shares: Vec<(String, String)> =
        sqlx::query_as("SELECT share_name, source_path FROM files_local_shares ORDER BY share_name")
            .fetch_all(&mut *db)
            .await
            .map_err(failed)?;
    let mounts: Vec<(String, String, String)> =
        sqlx::query_as("SELECT host, share, mount_path FROM files_network_shares ORDER BY created_at")
            .fetch_all(&mut *db)
            .await
            .map_err(failed)?;
    let timezone: Option<Option<String>> = sqlx::query_scalar("SELECT timezone FROM settings LIMIT 1")
        .fetch_optional(&mut *db)
        .await
        .map_err(failed)?;

    // Older 2.0 builds lack some of these columns: then no optional features are reported.
    let feature_row = match sqlx::query_as::<_, homeio_features::FeatureRow>(homeio_features::QUERY)
        .fetch_optional(&mut *db)
        .await
    {
        Ok(row) => row.unwrap_or_default(),
        Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some(UNDEFINED_COLUMN) => {
            homeio_features::FeatureRow::default()
        }
        Err(e) => return Err(failed(e)),
    };

    let mut leftovers = Vec::new();
    for (kind, sql) in [
        (LeftoverKind::PublicLinks, "SELECT count(*) FROM file_share_links"),
        (LeftoverKind::Photos, "SELECT count(*) FROM photos"),
        (LeftoverKind::AiKeys, "SELECT count(*) FROM mcp_keys"),
        (
            LeftoverKind::ScheduledTasks,
            "SELECT count(*) FROM scheduled_tasks",
        ),
    ] {
        // Older 2.0 builds may lack a table: nothing of it. Any other failure is reported.
        let count: i64 = match sqlx::query_scalar(sql).fetch_one(&mut *db).await {
            Ok(count) => count,
            Err(sqlx::Error::Database(e)) if e.code().as_deref() == Some(UNDEFINED_TABLE) => 0,
            Err(e) => return Err(failed(e)),
        };
        leftovers.push(Leftover {
            kind,
            count: usize::try_from(count).unwrap_or(0),
        });
    }

    let mut source_apps = Vec::with_capacity(apps.len());
    for row in apps {
        if let Some(app) = app(row, stacks_root).await {
            source_apps.push(app);
        }
    }

    Ok(Snapshot {
        accounts: users
            .into_iter()
            .map(|u| SourceAccount {
                password_hash: homeio_password::to_phc(&u.password_hash),
                username: u.username,
                two_factor: u.totp_enabled,
            })
            .collect(),
        apps: source_apps,
        loose_containers,
        links: links
            .into_iter()
            .map(|(name, url)| SourceLink { name, url })
            .collect(),
        shares: shares
            .into_iter()
            .map(|(name, path)| SourceShare {
                name,
                path: share_folder(files_root, &path),
            })
            .collect(),
        network_mounts: mounts
            .into_iter()
            .map(|(host, share, mount_path)| SourceMount {
                host,
                share,
                mount_path,
            })
            .collect(),
        timezone: timezone.flatten().filter(|tz| !tz.is_empty()),
        features: homeio_features::features(&feature_row, store_url),
        leftovers,
    })
}

fn failed(e: sqlx::Error) -> DomainError {
    DomainError::external("migration source database", e)
}

/// One app, with its compose found on disk (or in the database) and adapted for LarOS.
/// `None` (with a warning) when its id has nothing LarOS can use, like `___`.
async fn app(row: AppRow, stacks_root: &Path) -> Option<SourceApp> {
    let Ok(id) = AppId::normalize(&row.app_id) else {
        tracing::warn!(app = %row.app_id, "imported app id has no letters or digits; skipped");
        return None;
    };
    let recorded = PathBuf::from(&row.compose_path);
    let fallback = stacks_root.join(&row.app_id).join("docker-compose.yml");
    let mut found = None;
    for path in [&recorded, &fallback] {
        if let Ok(text) = tokio::fs::read_to_string(path).await {
            found = Some((text, path.parent().map(Path::to_path_buf)));
            break;
        }
    }

    // The stack's `.env` first, then the values the previous installation stored, which win.
    let mut vars = HashMap::new();
    if let Some((_, Some(dir))) = &found
        && let Ok(text) = tokio::fs::read_to_string(dir.join(".env")).await
    {
        vars = homeio_env::parse(&text);
    }
    if let Some(json) = &row.env_json
        && let Ok(serde_json::Value::Object(map)) = serde_json::from_str(json)
    {
        for (key, value) in map {
            let value = match value {
                serde_json::Value::String(s) => s,
                other => other.to_string(),
            };
            vars.insert(key, value);
        }
    }

    // Relative paths in the file pointed at its old folder; a compose kept only in
    // the database is anchored to the folder the previous installation would have written it to.
    let base = found
        .as_ref()
        .and_then(|(_, dir)| dir.clone())
        .unwrap_or_else(|| stacks_root.join(&row.app_id));
    let text = found.map(|(text, _)| text).or(row.custom_compose);
    let compose = text.and_then(|text| {
        match homeio_compose::adapt(&text, &row.stack_name, &vars, Some(&base)) {
            Ok(compose) => Some(compose),
            Err(e) => {
                tracing::warn!(app = %row.app_id, error = %e, "imported Compose file could not be adapted");
                None
            }
        }
    });

    let name = row.display_name.or(row.custom_name).unwrap_or(row.template_name);
    Some(SourceApp {
        id,
        // LarOS names have at most 64 characters.
        name: name.trim().chars().take(64).collect(),
        // LarOS only keeps web links; the previous installation also stores paths inside its own interface.
        icon: row
            .icon_url
            .filter(|icon| icon.starts_with("https://") || icon.starts_with("http://")),
        web_port: row
            .web_ui_port
            .and_then(|p| u16::try_from(p).ok())
            .filter(|p| *p != 0),
        project: row.stack_name,
        compose,
    })
}
/// the previous installation keeps a share's folder relative to its Files root (`Download/torrents`);
/// older rows may hold an absolute path. Either way, the absolute folder.
fn share_folder(files_root: &Path, path: &str) -> String {
    if path.starts_with('/') {
        return path.to_owned();
    }
    let path = path.trim_start_matches("./");
    files_root.join(path).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn share_folders_are_made_absolute_under_the_files_root() {
        let root = Path::new("/DATA");
        assert_eq!(share_folder(root, "Download/torrents"), "/DATA/Download/torrents");
        assert_eq!(share_folder(root, "./AVD"), "/DATA/AVD");
        assert_eq!(share_folder(root, "/mnt/usb/x"), "/mnt/usb/x");
    }

    #[tokio::test]
    async fn missing_install_is_unavailable() {
        let dir = tempfile::tempdir().unwrap_or_else(|e| panic!("{e}"));
        let source = HomeioSource::new(dir.path().join(".env"));
        assert!(matches!(source.read().await, Err(DomainError::Unavailable(_))));
    }
}
