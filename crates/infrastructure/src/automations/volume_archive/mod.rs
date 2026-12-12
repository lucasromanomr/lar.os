//! Local disk transfers. Pin both roots and verify the actual device before any write.
mod copy;
#[cfg(test)]
mod tests;
mod tree;

use async_trait::async_trait;
use bollard::{Docker, query_parameters::ListContainersOptionsBuilder};
use lar_domain::DomainError;
use lar_domain::automations::{ArchiveCounts, ArchiveRule, Archiver};
use lar_domain::backups::PlanStore;
use lar_domain::disks::{BlockDeviceProbe, Disk};
use sqlx::SqlitePool;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tokio::sync::Semaphore;

use crate::backups::SqlitePlanStore;
use crate::disks::LsblkProbe;

/// Serializes scheduled and manual copies, including after a caller disconnects.
#[derive(Debug)]
pub struct LocalArchiver {
    plans: SqlitePlanStore,
    root: PathBuf,
    data: PathBuf,
    slot: Arc<Semaphore>,
}

impl LocalArchiver {
    pub fn new(db: SqlitePool, root: &Path, data: &Path) -> Self {
        Self {
            plans: SqlitePlanStore::new(db),
            root: root.to_owned(),
            data: data.to_owned(),
            slot: Arc::new(Semaphore::new(1)),
        }
    }

    async fn exclusions(&self, data: &Path) -> Result<Vec<PathBuf>, DomainError> {
        let mut protected = vec![data.join("apps"), data.join("backup-staging")];
        if !self.root.starts_with(data) {
            protected.push(data.to_owned());
        }
        for plan in self.plans.list().await? {
            protected.push(self.root.join(plan.folder.as_str()));
        }
        let docker = Docker::connect_with_defaults().map_err(|_| unavailable())?;
        let options = ListContainersOptionsBuilder::new().all(true).build();
        let containers = docker
            .list_containers(Some(options))
            .await
            .map_err(|_| unavailable())?;
        for mount in containers.into_iter().flat_map(|c| c.mounts.unwrap_or_default()) {
            if let Some(source) = mount.source.filter(|s| s.starts_with('/')) {
                protected.push(PathBuf::from(source));
            }
        }
        Ok(protected)
    }
}

fn unavailable() -> DomainError {
    DomainError::Unavailable("volume archive")
}

fn device(disks: &[Disk], protected: &[PathBuf], mount: &Path, uuid: &str) -> Result<PathBuf, DomainError> {
    let mut matching = disks
        .iter()
        .filter(|d| d.is_external() && !d.holds_any(protected))
        .flat_map(|d| &d.partitions)
        .filter(|p| p.uuid.as_deref() == Some(uuid));
    let p = matching.next().ok_or_else(unavailable)?;
    if !matches!(p.fs_type.as_deref(), Some("ext4" | "xfs" | "f2fs"))
        || p.mount_point.as_deref() != Some(mount)
        || !p.other_mounts.is_empty()
        || matching.next().is_some()
    {
        return Err(unavailable());
    }
    Ok(Path::new("/dev").join(p.name.as_str()))
}

#[async_trait]
impl Archiver for LocalArchiver {
    async fn archive(&self, rule: &ArchiveRule) -> Result<ArchiveCounts, DomainError> {
        let slot = self.slot.clone().try_acquire_owned().map_err(|_| unavailable())?;
        let data = tokio::fs::canonicalize(&self.data)
            .await
            .map_err(|_| unavailable())?;
        let root = self.root.clone();
        let mount = root.join("Volumes").join(rule.volume());
        let disks = LsblkProbe.disks().await?;
        let dev = device(
            &disks,
            &["/".into(), root.clone(), data.clone()],
            &mount,
            rule.uuid(),
        )?;
        let excluded = self.exclusions(&data).await?;
        let rule = rule.clone();
        tokio::task::spawn_blocking(move || {
            let _slot = slot;
            tree::run(&root, &mount, &dev, &excluded, &rule)
        })
        .await
        .map_err(|_| unavailable())?
        .map_err(|e| {
            tracing::warn!(kind = ?e.kind(), "archive stopped before complete verification");
            unavailable()
        })
    }
}
