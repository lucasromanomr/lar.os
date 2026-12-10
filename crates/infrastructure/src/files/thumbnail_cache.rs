//! The on-disk cache shared by the thumbnail drawers.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use sha2::{Digest, Sha256};

/// SHA-256 of the real path, size and modification time: any change gives a new key.
pub(super) fn cache_key(real: &Path, len: u64, modified: Option<Duration>) -> String {
    let mut hash = Sha256::new();
    hash.update(real.as_os_str().as_bytes());
    hash.update([0]);
    hash.update(len.to_le_bytes());
    hash.update(modified.map_or(0, |d| d.as_nanos()).to_le_bytes());
    hash.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

pub(super) async fn write_atomic(target: &Path, bytes: &[u8]) -> std::io::Result<()> {
    // A name of its own, so two requests drawing the same page never write one file.
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let temp = target.with_extension(format!("{}.tmp", NEXT.fetch_add(1, Ordering::Relaxed)));
    tokio::fs::write(&temp, bytes).await?;
    tokio::fs::rename(&temp, target).await
}
