//! Stream a second repository through the existing rclone connection. No plaintext
//! extraction, temporary archive, mounted Drive or credentials in command arguments.

use super::PortableSnapshots;
use async_trait::async_trait;
use lar_domain::{
    DomainError,
    backups::{BackupRepo, ReplicaStatus, ReplicaTarget, SnapshotId},
    cloud_drives::{CloudDriveId, RCLONE_REMOTE},
};
use std::time::Duration;

fn failed() -> DomainError {
    DomainError::unavailable_rule("backup_upload_failed", "could not deliver the encrypted backup")
}

#[async_trait]
impl ReplicaTarget for PortableSnapshots {
    async fn writable(&self, drive: CloudDriveId) -> Result<(), DomainError> {
        self.writable_config(drive).await.map(|_| ())
    }

    async fn send(
        &self,
        source: &BackupRepo,
        snapshot: &SnapshotId,
        to: &ReplicaStatus,
    ) -> Result<(), DomainError> {
        let config = self.writable_config(to.drive).await?;
        let from = self.engine.repo_dir(source).await?;
        let path = format!("rclone:{RCLONE_REMOTE}:{}", to.folder.as_str());
        let remote = self.engine.restic(source, path.into());
        let short = Some(Duration::from_secs(300));
        let limit = Some(Duration::from_secs(6 * 3600));
        // Init refuses to replace an existing repository. Probe first to also
        // handle a restart after creating it but before acknowledging the first copy.
        if to.last_sent.is_none()
            && !remote
                .invoke(&["cat", "config"], short, None, Some(&config))
                .await?
                .ok()
        {
            let out = remote
                .invoke(
                    &["init", "--copy-chunker-params"],
                    short,
                    Some(&from),
                    Some(&config),
                )
                .await?;
            if !out.ok() {
                return Err(failed());
            }
        }
        // restic records the source id in each copied snapshot. A replay after
        // a lost acknowledgement does not duplicate the remote snapshot.
        let out = remote
            .invoke(&["copy", snapshot.as_str()], limit, Some(&from), Some(&config))
            .await?;
        if !out.ok() {
            return Err(failed());
        }
        if to.pending == 1 {
            let keep = to.keep_last.to_string();
            let args = ["forget", "--prune", "--group-by", "tags", "--keep-last", &keep];
            if !remote.invoke(&args, limit, None, Some(&config)).await?.ok() {
                return Err(failed());
            }
        }
        Ok(())
    }
}
