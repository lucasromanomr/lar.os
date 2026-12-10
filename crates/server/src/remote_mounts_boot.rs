//! Mounts the remote shares marked "auto mount" when the LarOS starts.
//!
//! The network may not be up yet at boot (DHCP, Wi-Fi), so entries that
//! fail are tried again a few times, then left to the user (the status
//! shows why). Shutdown is checked between entries and between passes; a
//! mount already running finishes (each is bounded by the adapter's timeout)
//! so it never leaves a half-made folder behind.

use std::time::Duration;

use lar_application::remote_mounts::AutoMountRemotes;
use tokio::task::JoinHandle;
use tokio_util::sync::CancellationToken;

/// Passes in total: at start and twice more.
pub const PASSES: u32 = 3;
/// Wait between passes.
pub const RETRY_AFTER: Duration = Duration::from_secs(30);

/// Runs up to [`PASSES`] auto-mount passes, `retry_after` apart, stopping
/// early once nothing fails or `cancel` fires.
pub fn spawn(auto: AutoMountRemotes, retry_after: Duration, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        for pass in 1..=PASSES {
            let keep_going = || !cancel.is_cancelled();
            let failed = match auto.execute(&keep_going).await {
                Ok(outcome) => {
                    for name in &outcome.mounted {
                        tracing::info!(%name, "remote share mounted");
                    }
                    for (name, why) in &outcome.failed {
                        tracing::warn!(%name, error = %why, pass, "remote share did not mount");
                    }
                    !outcome.failed.is_empty()
                }
                Err(e) => {
                    tracing::warn!(error = %e, pass, "remote auto-mount failed");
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
        tracing::debug!("remote auto-mount finished");
    })
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use async_trait::async_trait;
    use lar_application::remote_mounts::RemoteMountDeps;
    use lar_domain::DomainError;
    use lar_domain::remote_mounts::{
        MountTable, NetworkMounter, RemoteMount, RemoteMountInput, RemoteMountRepository, RemoteMountSpec,
        ShareKind,
    };
    use lar_infrastructure::remote_mounts::SqliteRemoteMountRepository;

    use super::*;

    /// Fails the first `fail_first` mounts, like a NAS whose network is not up yet.
    struct Mounter {
        calls: AtomicUsize,
        fail_first: usize,
        live: std::sync::Mutex<Vec<PathBuf>>,
    }

    #[async_trait]
    impl NetworkMounter for Mounter {
        async fn helper_installed(&self, _: ShareKind) -> bool {
            true
        }
        async fn mount(&self, m: &RemoteMount, _: Option<&Path>) -> Result<PathBuf, DomainError> {
            if self.calls.fetch_add(1, Ordering::SeqCst) < self.fail_first {
                return Err(DomainError::external("mount", "Host is down"));
            }
            let at = PathBuf::from("/DATA/Volumes").join(m.spec.name.as_str());
            self.live.lock().unwrap().push(at.clone());
            Ok(at)
        }
        async fn unmount(&self, _: &Path, _: bool) -> Result<(), DomainError> {
            Ok(())
        }
    }

    #[async_trait]
    impl MountTable for Mounter {
        async fn mounted(&self, _: ShareKind) -> Result<Vec<PathBuf>, DomainError> {
            Ok(self.live.lock().unwrap().clone())
        }
    }

    async fn auto(fail_first: usize) -> (AutoMountRemotes, Arc<Mounter>) {
        let pool = lar_infrastructure::db::memory().await.unwrap();
        let repo = Arc::new(SqliteRemoteMountRepository::new(pool));
        let spec = RemoteMountSpec::parse(RemoteMountInput {
            name: "NAS".into(),
            kind: ShareKind::Nfs,
            host: "nas".into(),
            share: "/srv".into(),
            username: None,
            password: None,
            version: None,
            read_only: false,
            auto_mount: true,
        })
        .unwrap();
        repo.insert(&spec).await.unwrap();
        let mounter = Arc::new(Mounter {
            calls: AtomicUsize::new(0),
            fail_first,
            live: std::sync::Mutex::default(),
        });
        let deps = RemoteMountDeps::new(repo, mounter.clone(), mounter.clone());
        (AutoMountRemotes::new(deps), mounter)
    }

    // Real time with short waits: SQLite's pool timeouts misfire under a paused clock.
    const SHORT: Duration = Duration::from_millis(10);

    #[tokio::test]
    async fn retries_until_the_share_mounts() {
        let (auto, mounter) = auto(1).await;
        spawn(auto, SHORT, CancellationToken::new()).await.unwrap();
        assert_eq!(mounter.calls.load(Ordering::SeqCst), 2);
    }

    #[tokio::test]
    async fn gives_up_after_the_last_pass() {
        let (auto, mounter) = auto(usize::MAX).await;
        spawn(auto, SHORT, CancellationToken::new()).await.unwrap();
        assert_eq!(mounter.calls.load(Ordering::SeqCst), PASSES as usize);
    }

    #[tokio::test]
    async fn cancelled_before_start_mounts_nothing() {
        let (auto, mounter) = auto(0).await;
        let cancel = CancellationToken::new();
        cancel.cancel();
        spawn(auto, RETRY_AFTER, cancel).await.unwrap();
        assert_eq!(mounter.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn stops_waiting_between_passes_on_shutdown() {
        let (auto, mounter) = auto(usize::MAX).await;
        let cancel = CancellationToken::new();
        let task = spawn(auto, Duration::from_secs(3600), cancel.clone());
        while mounter.calls.load(Ordering::SeqCst) == 0 {
            tokio::task::yield_now().await;
        }
        cancel.cancel();
        tokio::time::timeout(Duration::from_secs(1), task)
            .await
            .expect("auto-mount did not stop")
            .unwrap();
    }
}
