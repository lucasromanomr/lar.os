use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::volumes::{SpaceProbe, SpaceUsage};

/// Calls that may still be stuck in the kernel at once; past it, probes answer "unknown".
const MAX_PENDING: usize = 8;

/// Asks `statvfs(2)` on its own thread and with a deadline: a hung NFS or SMB
/// server can block the call for minutes, and the volumes list must not.
///
/// A timed-out call keeps its thread until the kernel gives up, so calls are
/// bounded: one at a time per path (a dead share is not asked again while its
/// call hangs) and [`MAX_PENDING`] in all. The threads are plain OS threads,
/// not Tokio's blocking pool, so a stuck one never starves other blocking
/// work nor holds up the runtime's shutdown.
#[derive(Debug, Clone)]
pub struct StatvfsSpaceProbe {
    timeout: Duration,
    pending: Arc<Mutex<HashSet<PathBuf>>>,
}

impl Default for StatvfsSpaceProbe {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(2),
            pending: Arc::default(),
        }
    }
}

fn lock(pending: &Mutex<HashSet<PathBuf>>) -> MutexGuard<'_, HashSet<PathBuf>> {
    // Every update is a single set operation, so a poisoned set is consistent.
    pending.lock().unwrap_or_else(PoisonError::into_inner)
}

impl StatvfsSpaceProbe {
    /// Claims a slot for `path`, or `false` when it is already being asked
    /// or too many calls are outstanding.
    fn claim(&self, path: &Path) -> bool {
        let mut pending = lock(&self.pending);
        if pending.len() >= MAX_PENDING || pending.contains(path) {
            return false;
        }
        pending.insert(path.to_owned())
    }

    /// Runs `statvfs` on its own thread; the slot is freed when the call returns.
    fn ask(
        &self,
        path: PathBuf,
    ) -> std::io::Result<tokio::sync::oneshot::Receiver<rustix::io::Result<rustix::fs::StatVfs>>> {
        let (tx, rx) = tokio::sync::oneshot::channel();
        let pending = self.pending.clone();
        let slot = path.clone();
        std::thread::Builder::new()
            .name("statvfs".into())
            .spawn(move || {
                let result = rustix::fs::statvfs(&path);
                lock(&pending).remove(&path);
                // The asker may have given up already.
                let _ = tx.send(result);
            })
            .inspect_err(|_| {
                lock(&self.pending).remove(&slot);
            })?;
        Ok(rx)
    }
}

#[async_trait]
impl SpaceProbe for StatvfsSpaceProbe {
    async fn usage(&self, mount_point: &Path) -> Result<Option<SpaceUsage>, DomainError> {
        if !self.claim(mount_point) {
            tracing::debug!(path = %mount_point.display(), "statvfs still pending, skipped");
            return Ok(None);
        }
        let answer = self
            .ask(mount_point.to_owned())
            .map_err(|e| DomainError::external("statvfs", e))?;
        let Ok(joined) = tokio::time::timeout(self.timeout, answer).await else {
            tracing::warn!(path = %mount_point.display(), "statvfs timed out");
            return Ok(None);
        };
        let stat = match joined.map_err(|e| DomainError::external("statvfs", e))? {
            Ok(stat) => stat,
            Err(e) => {
                tracing::debug!(path = %mount_point.display(), error = %e, "statvfs failed");
                return Ok(None);
            }
        };
        let total_bytes = stat.f_blocks.saturating_mul(stat.f_frsize);
        let free = stat.f_bfree.saturating_mul(stat.f_frsize);
        Ok(Some(SpaceUsage {
            total_bytes,
            used_bytes: total_bytes.saturating_sub(free),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn reads_a_real_filesystem() {
        let tmp = tempfile::tempdir().unwrap();
        let usage = StatvfsSpaceProbe::default()
            .usage(tmp.path())
            .await
            .unwrap()
            .unwrap();
        assert!(usage.total_bytes > 0 && usage.used_bytes <= usage.total_bytes);
        let missing = tmp.path().join("nope");
        assert_eq!(StatvfsSpaceProbe::default().usage(&missing).await.unwrap(), None);
    }

    #[tokio::test]
    async fn a_pending_path_is_not_asked_again_and_slots_are_freed() {
        let tmp = tempfile::tempdir().unwrap();
        let probe = StatvfsSpaceProbe::default();
        // As if an earlier call on this path were stuck in the kernel.
        lock(&probe.pending).insert(tmp.path().to_owned());
        assert_eq!(probe.usage(tmp.path()).await.unwrap(), None);
        lock(&probe.pending).clear();
        assert!(probe.usage(tmp.path()).await.unwrap().is_some());
        assert!(lock(&probe.pending).is_empty());
    }

    #[tokio::test]
    async fn too_many_pending_calls_answer_unknown() {
        let tmp = tempfile::tempdir().unwrap();
        let probe = StatvfsSpaceProbe::default();
        for n in 0..MAX_PENDING {
            lock(&probe.pending).insert(PathBuf::from(format!("/stuck/{n}")));
        }
        assert_eq!(probe.usage(tmp.path()).await.unwrap(), None);
    }
}
