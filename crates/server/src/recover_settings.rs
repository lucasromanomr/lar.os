//! The offline administrative step for applying settings prepared by Backups.

use std::fs::File;
use std::path::{Path, PathBuf};

use anyhow::{Context, ensure};
use lar_infrastructure::settings_transfer::SqliteSettingsSnapshot;

pub(super) async fn apply(prepared: &Path) -> anyhow::Result<()> {
    require_stopped_service().await?;
    let prepared = tokio::fs::canonicalize(prepared)
        .await
        .context("open the prepared settings file")?;
    let data = data_dir(&prepared).context("use the settings.db path shown by Backups recovery")?;
    let _instance = lock_data_dir(&data)?;
    let target = data.join("lar.db");
    ensure!(
        tokio::fs::metadata(&target).await.is_ok_and(|m| m.is_file()),
        "install LarOS before recovering its settings"
    );
    let pool = lar_infrastructure::db::open(&target)
        .await
        .context("open the fresh LarOS database")?;
    let settings = SqliteSettingsSnapshot::new(pool.clone(), data.join("cache/settings-transfer"));
    let recovered = settings
        .recover(&prepared)
        .await
        .context("recover the settings")?;
    pool.close().await;
    println!(
        "Restored {} settings tables. Start LarOS and sign in with the recovered account.",
        recovered.tables
    );
    Ok(())
}

/// Locks the directory inode rather than a file moved by factory reset.
pub(super) fn lock_data_dir(data: &Path) -> anyhow::Result<File> {
    let dir = File::open(data).with_context(|| format!("open {}", data.display()))?;
    dir.try_lock()
        .with_context(|| format!("lock {} (stop the other LarOS process first)", data.display()))?;
    Ok(dir)
}

fn data_dir(prepared: &Path) -> Option<PathBuf> {
    if prepared.file_name()? != "settings.db" {
        return None;
    }
    let recovery = prepared.parent()?.parent()?;
    let cache = recovery.parent()?;
    if recovery.file_name()? != "recovery" || cache.file_name()? != "cache" {
        return None;
    }
    Some(cache.parent()?.to_path_buf())
}

async fn require_stopped_service() -> anyhow::Result<()> {
    if !tokio::fs::try_exists("/run/systemd/system").await? {
        return Ok(());
    }
    let state = tokio::process::Command::new("systemctl")
        .args(["show", "--property=ActiveState", "--value", "lar.service"])
        .output()
        .await
        .context("check that the LarOS service is stopped")?;
    let output = String::from_utf8_lossy(&state.stdout);
    ensure!(
        state.status.success() && matches!(output.trim(), "inactive" | "failed"),
        "stop lar.service before applying a recovery"
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_processes_cannot_use_the_same_data_directory() {
        let data = tempfile::tempdir().unwrap();
        let live = lock_data_dir(data.path()).unwrap();
        assert!(lock_data_dir(data.path()).is_err());
        drop(live);
        assert!(lock_data_dir(data.path()).is_ok());
    }

    #[test]
    fn uses_the_data_dir_that_prepared_the_file() {
        assert_eq!(
            data_dir(Path::new("/var/lib/lar/cache/recovery/.tmp12/settings.db")),
            Some("/var/lib/lar".into())
        );
        assert_eq!(data_dir(Path::new("/tmp/settings.db")), None);
        assert_eq!(
            data_dir(Path::new("/var/lib/lar/cache/recovery/.tmp12/other.db")),
            None
        );
    }
}
