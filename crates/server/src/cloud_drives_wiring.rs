//! Builds the cloud drives feature and mounts the drives marked "auto mount"
//! when the Lar starts.
//!
//! The network may not be up yet at boot, so drives that fail are tried
//! again a few times, then left to the user (the status shows why).
//! Shutdown is checked between drives and between passes.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lar_api::cloud_drives::CloudDrivesState;
use lar_application::cloud_drives::{
    AutoMountCloudDrives, CloudDriveDeps, CreateCloudDrive, DeleteCloudDrive, FinishSignIn, ListCloudDrives,
    MountCloudDrive, StartSignIn, UnmountCloudDrive, UpdateCloudDrive,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::cloud_drives::{
    RcloneAuthorizer, RcloneConfigDir, RcloneMounter, SqliteCloudDriveRepository,
};
use lar_infrastructure::remote_mounts::ProcMountTable;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Passes in total: at start and twice more.
pub const PASSES: u32 = 3;
/// Wait between passes.
pub const RETRY_AFTER: Duration = Duration::from_secs(30);

/// What the composition root needs from this feature.
#[derive(Debug)]
pub struct CloudDrives {
    pub state: CloudDrivesState,
    pub auto_mount: AutoMountCloudDrives,
    /// Also read by the volumes list; stopped last at shutdown.
    pub mounter: Arc<RcloneMounter>,
    pub repo: Arc<SqliteCloudDriveRepository>,
}

/// Wires the adapters: config files under `<data>/cloud-drives`, mounts under
/// `volumes` (absolute), every mount process a child of `shutdown`.
pub fn build(
    db: SqlitePool,
    data_dir: &Path,
    volumes: &Path,
    shutdown: &CancellationToken,
) -> anyhow::Result<CloudDrives> {
    // rclone gets absolute paths only (they are never read as options).
    let data_dir = std::fs::canonicalize(data_dir)?;
    let configs = RcloneConfigDir::new(data_dir.join("cloud-drives"));
    let repo = Arc::new(SqliteCloudDriveRepository::new(db));
    let mounter = Arc::new(RcloneMounter::new(
        volumes.to_path_buf(),
        configs.clone(),
        ProcMountTable::default(),
        shutdown.child_token(),
    ));
    let authorizer = Arc::new(RcloneAuthorizer::new(configs.clone())?);
    let deps = CloudDriveDeps::new(repo.clone(), Arc::new(configs), mounter.clone(), authorizer);
    Ok(CloudDrives {
        state: CloudDrivesState {
            list: ListCloudDrives::new(deps.clone()),
            create: CreateCloudDrive::new(deps.clone()),
            start_sign_in: StartSignIn::new(deps.clone()),
            finish_sign_in: FinishSignIn::new(deps.clone()),
            update: UpdateCloudDrive::new(deps.clone()),
            delete: DeleteCloudDrive::new(deps.clone()),
            mount: MountCloudDrive::new(deps.clone()),
            unmount: UnmountCloudDrive::new(deps.clone()),
        },
        auto_mount: AutoMountCloudDrives::new(deps),
        mounter,
        repo,
    })
}

/// Runs up to [`PASSES`] auto-mount passes, `retry_after` apart, stopping
/// early once nothing fails or `cancel` fires.
pub fn spawn_auto_mount(
    auto: AutoMountCloudDrives,
    retry_after: Duration,
    cancel: CancellationToken,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        for pass in 1..=PASSES {
            let keep_going = || !cancel.is_cancelled();
            let failed = match auto.execute(&keep_going).await {
                Ok(outcome) => {
                    for name in &outcome.mounted {
                        tracing::info!(%name, "cloud drive mounted");
                    }
                    for (name, why) in &outcome.failed {
                        tracing::warn!(%name, error = %why, pass, "cloud drive did not mount");
                    }
                    !outcome.failed.is_empty()
                }
                Err(e) => {
                    tracing::warn!(error = %e, pass, "cloud drive auto-mount failed");
                    true
                }
            };
            if !failed || pass == PASSES {
                break;
            }
            tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep(retry_after) => {}
            }
        }
        tracing::debug!("cloud drive auto-mount finished");
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_application::cloud_drives::ListCloudDrives;

    use super::*;

    #[tokio::test]
    async fn builds_and_an_empty_auto_mount_ends_at_once() {
        let tmp = tempfile::tempdir().unwrap();
        let db = lar_infrastructure::db::memory().await.unwrap();
        let shutdown = CancellationToken::new();
        let cloud = build(db, tmp.path(), &tmp.path().join("Volumes"), &shutdown).unwrap();
        let listing = ListCloudDrives::clone(&cloud.state.list).execute().await.unwrap();
        assert!(listing.drives.is_empty());
        tokio::time::timeout(
            Duration::from_secs(5),
            spawn_auto_mount(cloud.auto_mount, Duration::from_secs(3600), shutdown.clone()),
        )
        .await
        .unwrap()
        .unwrap();
        cloud.mounter.stop_all().await;
    }
}
