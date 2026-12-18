//! The settings part of the database, out as a standalone SQLite file and back in.
//!
//! Export copies the database with `VACUUM INTO`, drops every table that is not a setting and
//! vacuums again, so nothing dropped survives in free pages. Import attaches the file and, in one
//! transaction, replaces each setting table's rows with the file's, using only the columns both
//! sides know, so a file from an older or newer LarOS still fits.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::settings_transfer::{ImportReport, SettingsSnapshot};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{Connection, SqliteConnection, SqlitePool};

/// Tables that travel, parents before children. Everything else stays with the machine:
/// sessions, history, the activity log, notifications, the file index and trash, installed apps
/// and their routes and certificates (their files live outside the database), and the network.
const TRANSFERABLE: &[&str] = &[
    "settings_values",
    "auth_users",
    "account_profiles",
    "two_factor_totp",
    "two_factor_recovery_codes",
    "passkeys_credentials",
    "api_tokens",
    "app_access_grants",
    "app_access_groups",
    "app_group_members",
    "app_group_grants",
    "home_usage",
    "links_entries",
    "desktop_layout_items",
    "files_sidebar",
    "files_member_sidebar",
    "files_index_settings",
    "notifications_channels",
    "notifications_delivery",
    "automations_rules",
    "power_energy_settings",
    "power_schedule",
    "power_wol_devices",
    "ups_settings",
    "shares_items",
    "shares_time_machine",
    "share_links_links",
    "share_links_grants",
    "remote_mounts_entries",
    "cloud_drives_entries",
    "certificates_acme",
    "certificates_dns_tokens",
    "cloudflare_tunnel",
    "tailscale_exposures",
    "ddns_settings",
    "wireguard_server",
    "wireguard_clients",
    "docker_space_auto_clean",
    "disks_alerts",
    "backups_plans",
    "store_sources",
];
const MIGRATIONS: &str = "_sqlx_migrations";

/// The SQLite adapter; works in a scratch folder for the temporary copies.
#[derive(Debug, Clone)]
pub struct SqliteSettingsSnapshot {
    pool: SqlitePool,
    scratch: PathBuf,
}

fn db(e: sqlx::Error) -> DomainError {
    DomainError::external("database", e)
}

fn io(e: std::io::Error) -> DomainError {
    DomainError::external("settings transfer", e)
}

fn not_a_file() -> DomainError {
    DomainError::invalid("settings_transfer_not_a_file", "not a LarOS settings file")
}

/// A name from our own list or our own schema, quoted for SQL.
fn quoted(name: &str) -> String {
    format!("\"{}\"", name.replace('"', "\"\""))
}

/// Removes the file when dropped, whatever happened.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

impl SqliteSettingsSnapshot {
    pub fn new(pool: SqlitePool, scratch: PathBuf) -> Self {
        Self { pool, scratch }
    }

    async fn scratch_file(&self, kind: &str) -> Result<Scratch, DomainError> {
        tokio::fs::create_dir_all(&self.scratch).await.map_err(io)?;
        let mut id = [0u8; 8];
        getrandom::fill(&mut id).map_err(|e| DomainError::external("random", e))?;
        let name = format!(
            "{kind}-{}.db",
            id.iter().map(|b| format!("{b:02x}")).collect::<String>()
        );
        Ok(Scratch(self.scratch.join(name)))
    }

    /// Takes transferable settings from a database prepared by backup recovery.
    pub async fn recover(&self, path: &Path) -> Result<ImportReport, DomainError> {
        let mut url = reqwest::Url::from_file_path(path).map_err(|()| not_a_file())?;
        url.set_query(Some("mode=ro&immutable=1"));
        self.attach_and_replace(url.as_str(), true).await
    }

    async fn attach_and_replace(&self, source: &str, recovery: bool) -> Result<ImportReport, DomainError> {
        let mut conn = self.pool.acquire().await.map_err(db)?;
        sqlx::query("ATTACH DATABASE ? AS imported")
            .bind(source)
            .execute(&mut *conn)
            .await
            .map_err(|_| not_a_file())?;
        let result = replace(&mut conn, recovery).await;
        let _ = sqlx::query("DETACH DATABASE imported").execute(&mut *conn).await;
        result
    }
}

async fn open_copy(path: &Path) -> Result<SqliteConnection, DomainError> {
    SqliteConnection::connect_with(&SqliteConnectOptions::new().filename(path).foreign_keys(false))
        .await
        .map_err(db)
}

/// Table names in `schema` (`main` or `imported`), real tables only.
async fn tables(conn: &mut SqliteConnection, schema: &str) -> Result<Vec<String>, DomainError> {
    let sql =
        format!("SELECT name FROM {schema}.sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_all(&mut *conn)
        .await
        .map_err(db)
}

async fn columns(conn: &mut SqliteConnection, schema: &str, table: &str) -> Result<Vec<String>, DomainError> {
    let sql = format!(
        "SELECT name FROM pragma_table_info({}, '{schema}')",
        quoted_literal(table)
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_all(&mut *conn)
        .await
        .map_err(db)
}

fn quoted_literal(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

async fn newest_migration(conn: &mut SqliteConnection, schema: &str) -> Result<i64, DomainError> {
    let sql = format!("SELECT COALESCE(MAX(version), 0) FROM {schema}.{MIGRATIONS}");
    sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
        .fetch_one(&mut *conn)
        .await
        .map_err(|_| not_a_file())
}

#[async_trait]
impl SettingsSnapshot for SqliteSettingsSnapshot {
    async fn export(&self) -> Result<Vec<u8>, DomainError> {
        let file = self.scratch_file("export").await?;
        let target = file
            .0
            .to_str()
            .ok_or_else(|| io(std::io::Error::other("path is not UTF-8")))?;
        sqlx::query("VACUUM INTO ?")
            .bind(target)
            .execute(&self.pool)
            .await
            .map_err(db)?;
        let mut copy = open_copy(&file.0).await?;
        // Virtual tables take their shadow tables with them, so a second pass drops what is left.
        for _ in 0..2 {
            for table in tables(&mut copy, "main").await? {
                if table != MIGRATIONS && !TRANSFERABLE.contains(&table.as_str()) {
                    let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
                        "DROP TABLE IF EXISTS {}",
                        quoted(&table)
                    )))
                    .execute(&mut copy)
                    .await;
                }
            }
        }
        sqlx::query("VACUUM").execute(&mut copy).await.map_err(db)?;
        copy.close().await.map_err(db)?;
        tokio::fs::read(&file.0).await.map_err(io)
    }

    async fn import(&self, plain: Vec<u8>) -> Result<ImportReport, DomainError> {
        if !plain.starts_with(b"SQLite format 3\0") {
            return Err(not_a_file());
        }
        let file = self.scratch_file("import").await?;
        tokio::fs::write(&file.0, &plain).await.map_err(io)?;
        let path = file
            .0
            .to_str()
            .ok_or_else(|| io(std::io::Error::other("path is not UTF-8")))?;
        self.attach_and_replace(path, false).await
    }
}

/// Copies every transferable table from `imported` into `main` in one transaction.
async fn replace(conn: &mut SqliteConnection, recovery: bool) -> Result<ImportReport, DomainError> {
    let theirs = tables(conn, "imported").await.map_err(|_| not_a_file())?;
    let ours = tables(conn, "main").await?;
    // A file without accounts would lock everyone out.
    let accounts: i64 = if theirs.iter().any(|t| t == "auth_users") {
        sqlx::query_scalar("SELECT COUNT(*) FROM imported.auth_users")
            .fetch_one(&mut *conn)
            .await
            .map_err(|_| not_a_file())?
    } else {
        0
    };
    if accounts == 0 {
        return Err(not_a_file());
    }
    let (their_version, our_version) = (
        newest_migration(conn, "imported").await?,
        newest_migration(conn, "main").await?,
    );
    if their_version > our_version {
        return Err(DomainError::invalid(
            "settings_transfer_newer",
            "the file comes from a newer LarOS; update first",
        ));
    }
    let mut tx = conn.begin().await.map_err(db)?;
    if recovery {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM apps_installed")
            .fetch_one(&mut *tx)
            .await
            .map_err(db)?;
        if count != 0 {
            return Err(DomainError::conflict(
                "backup_recovery_server_in_use",
                "recover settings on a fresh server before installing apps",
            ));
        }
    }
    sqlx::query("PRAGMA defer_foreign_keys = ON")
        .execute(&mut *tx)
        .await
        .map_err(db)?;
    let mut count = 0;
    // Children first when clearing, so cascades never touch rows already copied.
    for table in TRANSFERABLE.iter().rev().filter(|t| ours.iter().any(|o| o == *t)) {
        sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM main.{}", quoted(table))))
            .execute(&mut *tx)
            .await
            .map_err(db)?;
    }
    for table in TRANSFERABLE
        .iter()
        .filter(|t| ours.iter().any(|o| o == *t) && theirs.iter().any(|o| o == *t))
    {
        let their_columns = columns(&mut tx, "imported", table).await?;
        let shared: Vec<String> = columns(&mut tx, "main", table)
            .await?
            .into_iter()
            .filter(|c| their_columns.contains(c))
            .map(|c| quoted(&c))
            .collect();
        if shared.is_empty() {
            continue;
        }
        let list = shared.join(", ");
        let sql = format!(
            "INSERT INTO main.{t} ({list}) SELECT {list} FROM imported.{t}",
            t = quoted(table)
        );
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut *tx)
            .await
            .map_err(incompatible)?;
        count += 1;
    }
    if recovery {
        // Paths may resolve to a different disk on the new server. Let the
        // operator verify each destination before resuming writes and pruning.
        sqlx::query("UPDATE backups_plans SET schedule_enabled = 0")
            .execute(&mut *tx)
            .await
            .map_err(incompatible)?;
    }
    tx.commit().await.map_err(incompatible)?;
    Ok(ImportReport { tables: count })
}

fn incompatible(e: sqlx::Error) -> DomainError {
    tracing::warn!(error = %e, "settings import refused");
    DomainError::invalid(
        "settings_transfer_incompatible",
        "the file's settings do not fit this LarOS",
    )
}

#[cfg(test)]
#[path = "sqlite_settings_snapshot_tests.rs"]
mod tests;
