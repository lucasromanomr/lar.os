//! The shares feature's coordinator, shared by the server and `lar migrate`.

use std::path::Path;
use std::sync::Arc;

use lar_application::shares::SharesCoordinator;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::shares::{FilesRootFolders, SambaConfFile, SqliteShareStore, SystemSamba};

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
