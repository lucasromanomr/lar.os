//! Managed app file selection for settings snapshots and in-place recovery.

use super::{LocalBackupSources, absolute, mount_points};
use lar_domain::{DomainError, apps::AppId, backups::SourcePaths};

/// Files managed by LarOS in an app definition directory.
const APP_SETTINGS: &[&str] = &[
    "docker-compose.yml",
    "docker-compose.prev.yml",
    "docker-compose.base.yml",
    "docker-compose.original.yml",
    "approval.sha256",
];

impl LocalBackupSources {
    /// Only LarOS-managed files; never replace the containing directory on restore.
    pub(super) async fn app_settings(
        &self,
        id: &AppId,
        include_missing: bool,
    ) -> Result<SourcePaths, DomainError> {
        let apps = absolute(&self.layout.apps_dir).await?;
        let dir = apps.join(id.as_str());
        let moved = crate::apps::data_location::has_record(&apps, id).await?;
        let info = tokio::fs::symlink_metadata(&dir)
            .await
            .map_err(|e| DomainError::external("backup app settings", e))?;
        if !info.is_dir() {
            return Err(DomainError::Forbidden);
        }
        let mounts = tokio::fs::read_to_string("/proc/self/mountinfo")
            .await
            .map_err(|e| DomainError::external("backup mounts", e))?;
        let mounts = mount_points(&mounts);
        if mounts.contains(&dir) {
            return Err(DomainError::Forbidden);
        }
        let mut paths = Vec::new();
        for name in APP_SETTINGS {
            // The rendered file embeds this machine's physical disk path.
            // Keep the logical Compose definitions portable in either direction.
            if moved && *name == "docker-compose.yml" {
                continue;
            }
            let path = dir.join(name);
            match tokio::fs::symlink_metadata(&path).await {
                Ok(info) if info.is_file() && !mounts.contains(&path) => paths.push(path),
                Ok(_) => return Err(DomainError::Forbidden),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    if include_missing {
                        paths.push(path);
                    }
                }
                Err(e) => return Err(DomainError::external("backup app settings", e)),
            }
        }
        if paths.is_empty() {
            return Err(DomainError::Invalid("app has no managed settings files".into()));
        }
        Ok(SourcePaths {
            paths,
            ..Default::default()
        })
    }
}
