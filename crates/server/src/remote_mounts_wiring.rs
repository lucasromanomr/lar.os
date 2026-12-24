//! Folders of other machines (SMB, NFS), mounted beside the USB disks.

use std::path::Path;
use std::sync::Arc;

use lar_api::remote_mounts::RemoteMountsState;
use lar_application::remote_mounts::{
    AutoMountRemotes, CreateRemoteMount, DeleteRemoteMount, DiscoverShares, ListRemoteMounts, MountRemote,
    RemoteMountDeps, UnmountRemote, UpdateRemoteMount,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::remote_mounts::{
    CommandShareBrowser, CredentialsDir, ProcMountTable, SqliteRemoteMountRepository, SystemNetworkMounter,
};

/// The saved passwords go below `data_dir`, which only root may enter. The second value mounts
/// at boot what is marked for it.
pub fn build(db: SqlitePool, data_dir: &Path, volumes: &Path) -> (RemoteMountsState, AutoMountRemotes) {
    let mount_table = ProcMountTable::default();
    let remote_deps = RemoteMountDeps::new(
        Arc::new(SqliteRemoteMountRepository::new(db)),
        Arc::new(SystemNetworkMounter::new(
            volumes.to_path_buf(),
            CredentialsDir::new(data_dir.join("remote-mounts")),
            mount_table.clone(),
        )),
        Arc::new(mount_table),
    );
    let remote_mounts = RemoteMountsState {
        list: ListRemoteMounts::new(remote_deps.clone()),
        create: CreateRemoteMount::new(remote_deps.clone()),
        update: UpdateRemoteMount::new(remote_deps.clone()),
        delete: DeleteRemoteMount::new(remote_deps.clone()),
        mount: MountRemote::new(remote_deps.clone()),
        unmount: UnmountRemote::new(remote_deps.clone()),
        discover: DiscoverShares::new(Arc::new(CommandShareBrowser)),
        tasks: tokio_util::task::TaskTracker::new(),
    };
    (remote_mounts, AutoMountRemotes::new(remote_deps))
}
