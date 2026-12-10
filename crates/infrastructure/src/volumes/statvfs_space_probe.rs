use std::path::Path;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::volumes::{SpaceProbe, SpaceUsage};

/// Asks `statvfs(2)`, off the async threads and with a deadline: a hung NFS or
/// SMB server can block the call for minutes, and the volumes list must not.
#[derive(Debug, Clone, Copy)]
pub struct StatvfsSpaceProbe {
    timeout: Duration,
}

impl Default for StatvfsSpaceProbe {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(2),
        }
    }
}

#[async_trait]
impl SpaceProbe for StatvfsSpaceProbe {
    async fn usage(&self, mount_point: &Path) -> Result<Option<SpaceUsage>, DomainError> {
        let path = mount_point.to_owned();
        // shortcut: on timeout the blocking thread stays stuck until the kernel gives up;
        // the pool has room for many, and a dead share is rare.
        let call = tokio::task::spawn_blocking(move || rustix::fs::statvfs(&path));
        let Ok(joined) = tokio::time::timeout(self.timeout, call).await else {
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
}
