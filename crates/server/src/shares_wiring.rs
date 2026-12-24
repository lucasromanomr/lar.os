//! The shares feature. Its coordinator is shared by the server and `lar migrate`.

use std::path::Path;
use std::sync::Arc;

use lar_api::shares::SharesState;
use lar_application::shares::{
    CreateShare, DeleteShare, GetTimeMachine, ListShares, SetSmbPassword, SetTimeMachine, SetUpSamba,
    SharesCoordinator, SyncShares, UpdateShare,
};
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SqliteUserRepository;
use lar_infrastructure::shares::{
    FilesRootFolders, SambaConfFile, SmbpasswdUsers, SqliteShareStore, SystemSamba,
};
use tokio_util::sync::CancellationToken;

use crate::config::Config;

/// Shares kept in the database, folders inside `files_root` (already resolved),
/// and LarOS's Samba include file.
pub fn coordinator(config: &Config, db: SqlitePool, files_root: &Path) -> anyhow::Result<SharesCoordinator> {
    Ok(SharesCoordinator::new(
        Arc::new(SqliteShareStore::new(db)),
        Arc::new(FilesRootFolders::new(files_root.to_path_buf())),
        Arc::new(SambaConfFile::new(
            &config.samba_conf,
            "/etc/samba/smb.conf".into(),
        )?),
        Arc::new(SystemSamba::default()),
    ))
}

/// Builds the state and syncs Samba's files with the database in the background.
pub fn build(
    config: &Config,
    db: SqlitePool,
    files_root: &Path,
    users: Arc<SqliteUserRepository>,
    stop: CancellationToken,
) -> anyhow::Result<SharesState> {
    let share_changes = coordinator(config, db, files_root)?;
    let shares = SharesState {
        list: ListShares::new(share_changes.clone()),
        create: CreateShare::new(share_changes.clone(), users.clone()),
        update: UpdateShare::new(share_changes.clone(), users.clone()),
        delete: DeleteShare::new(share_changes.clone()),
        set_password: SetSmbPassword::new(share_changes.clone(), users.clone(), Arc::new(SmbpasswdUsers)),
        get_time_machine: GetTimeMachine::new(share_changes.clone()),
        set_time_machine: SetTimeMachine::new(share_changes.clone(), users),
        setup: SetUpSamba::new(share_changes.clone()),
    };
    sync_at_start(config, share_changes, stop);
    Ok(shares)
}

/// Rewrites Samba's include file from the database once at start (nothing without Samba)
/// and, outside trial mode, adds its include line to smb.conf when missing, so installs
/// and updates need no manual step. In trial mode the previous installation serves from the same smb.conf.
/// Cancelling midway is safe: both files are swapped in by a single rename.
fn sync_at_start(config: &Config, share_changes: SharesCoordinator, stop: CancellationToken) {
    let sync_shares = if config.trial {
        SyncShares::new(share_changes)
    } else {
        SyncShares::new(share_changes).setting_up_samba()
    };
    tokio::spawn(async move {
        tokio::select! {
            () = stop.cancelled() => {}
            result = sync_shares.execute() => {
                if let Err(e) = result {
                    tracing::warn!(error = %e, "could not sync Samba shares at start-up");
                }
            }
        }
    });
}
