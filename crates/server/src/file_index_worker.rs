//! The file index's background pass: walks the files root folder by folder, reading again only
//! folders whose stamp changed (every folder once a day), and keeps out of the way. It waits a
//! minute after start, rests between folders, and pauses while the server is busy (high load,
//! or a video being converted or transcoded), so it never competes with someone watching.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lar_application::files::IndexFolder;
use lar_domain::files::{BusyProbe, FileIndexStore, IndexActivity, RelativePath};
use lar_infrastructure::files::IndexSignals;
use tokio::task::JoinHandle;
use tokio::time::{Instant, sleep};
use tokio_util::sync::CancellationToken;

/// A pass this often; an unchanged folder costs one `stat`.
pub const EVERY: Duration = Duration::from_secs(10 * 60);
/// Every folder read again this often, to catch files edited in place.
const FULL_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// The first pass waits this long after start, so the boot settles first.
const START_DELAY: Duration = Duration::from_secs(60);
/// A request (a search) this soon after a pass ended does not start another.
const QUIET: Duration = Duration::from_secs(30);
/// Rest after reading a folder, and after every [`STAMPS_PER_REST`] unchanged ones.
const REST: Duration = Duration::from_millis(15);
const STAMPS_PER_REST: usize = 200;
/// How often the pass checks the load, and how long it waits when the server is busy.
const BUSY_CHECK: Duration = Duration::from_secs(2);
const BUSY_WAIT: Duration = Duration::from_secs(15);
/// How often the pass checks it was not turned off meanwhile (in folders).
const SETTINGS_CHECK: usize = 500;

/// What the pass needs.
#[derive(Clone)]
pub struct Worker {
    pub store: Arc<dyn FileIndexStore>,
    pub step: IndexFolder,
    pub probe: Arc<dyn BusyProbe>,
    pub signals: IndexSignals,
}

/// How a pass ended.
#[derive(Debug, PartialEq, Eq)]
enum Pass {
    Done,
    Stopped,
}

/// Runs passes until `cancel` fires: after [`START_DELAY`], every `every`, and on request.
pub fn spawn(worker: Worker, every: Duration, cancel: CancellationToken) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut due = Instant::now() + START_DELAY;
        let mut last_end: Option<Instant> = None;
        loop {
            let requested = tokio::select! {
                () = cancel.cancelled() => break,
                () = tokio::time::sleep_until(due) => false,
                () = worker.signals.requested() => true,
            };
            let Ok(settings) = worker.store.settings().await else {
                continue;
            };
            if !settings.enabled {
                worker.signals.set_activity(IndexActivity::Idle);
                continue;
            }
            if requested && settings.ready && last_end.is_some_and(|end| end.elapsed() < QUIET) {
                continue;
            }
            let full = settings
                .last_full_pass
                .is_none_or(|at| at.elapsed().unwrap_or_default() >= FULL_EVERY);
            let outcome = worker.run(full, &cancel).await;
            worker.signals.set_activity(IndexActivity::Idle);
            if outcome == Pass::Done
                && let Err(e) = worker.store.finish_pass(SystemTime::now(), full).await
            {
                tracing::warn!(error = %e, "file index pass not recorded");
            }
            last_end = Some(Instant::now());
            due = Instant::now() + every;
        }
        tracing::debug!("file index stopped");
    })
}

impl Worker {
    /// One walk from the root, breadth first.
    async fn run(&self, full: bool, cancel: &CancellationToken) -> Pass {
        self.signals.set_activity(IndexActivity::Scanning);
        let mut queue = VecDeque::from([RelativePath::root()]);
        let (mut visited, mut unchanged) = (0usize, 0usize);
        let mut checked = Instant::now();
        while let Some(dir) = queue.pop_front() {
            if cancel.is_cancelled() {
                return Pass::Stopped;
            }
            if checked.elapsed() >= BUSY_CHECK {
                if !self.wait_until_quiet(cancel).await {
                    return Pass::Stopped;
                }
                checked = Instant::now();
            }
            visited += 1;
            if visited % SETTINGS_CHECK == 0 && !self.store.settings().await.is_ok_and(|s| s.enabled) {
                return Pass::Stopped;
            }
            match self.step.execute(&dir, full).await {
                Ok(step) => {
                    queue.extend(step.children);
                    unchanged += usize::from(!step.read);
                    if step.read || unchanged % STAMPS_PER_REST == 0 {
                        sleep(REST).await;
                    }
                }
                Err(e) => tracing::debug!(dir = %dir, error = %e, "file index skipped a folder"),
            }
        }
        Pass::Done
    }

    /// Waits while the server is busy; `false` when shut down meanwhile.
    async fn wait_until_quiet(&self, cancel: &CancellationToken) -> bool {
        while self.probe.busy().await {
            self.signals.set_activity(IndexActivity::Paused);
            tokio::select! {
                () = cancel.cancelled() => return false,
                () = sleep(BUSY_WAIT) => {}
            }
        }
        self.signals.set_activity(IndexActivity::Scanning);
        true
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicBool, Ordering};

    use async_trait::async_trait;
    use lar_domain::files::{IndexControl, SearchQuery};
    use lar_infrastructure::db;
    use lar_infrastructure::files::{LocalFolderScanner, SqliteFileIndex};

    use super::*;

    struct Probe(AtomicBool);

    #[async_trait]
    impl BusyProbe for Probe {
        async fn busy(&self) -> bool {
            self.0.load(Ordering::SeqCst)
        }
    }

    async fn worker(root: &std::path::Path) -> (Worker, Arc<SqliteFileIndex>) {
        let store = Arc::new(SqliteFileIndex::new(db::memory().await.unwrap()));
        let scanner = Arc::new(LocalFolderScanner::open(root).unwrap());
        let worker = Worker {
            store: store.clone(),
            step: IndexFolder::new(store.clone(), scanner),
            probe: Arc::new(Probe(AtomicBool::new(false))),
            signals: IndexSignals::default(),
        };
        (worker, store)
    }

    #[tokio::test]
    async fn a_pass_indexes_the_tree_and_the_next_one_catches_changes() {
        let tmp = tempfile::tempdir().unwrap();
        fs::create_dir_all(tmp.path().join("Media/Films")).unwrap();
        fs::write(tmp.path().join("Media/Films/Big Trip.mkv"), "x").unwrap();
        let (worker, store) = worker(tmp.path()).await;
        assert_eq!(worker.run(false, &CancellationToken::new()).await, Pass::Done);
        assert_eq!(worker.signals.activity(), IndexActivity::Scanning);
        let query = |text: &str| {
            SearchQuery::new(RelativePath::root(), text, None, None, None, SystemTime::now()).unwrap()
        };
        assert_eq!(store.search(&query("trip")).await.unwrap().entries.len(), 1);
        fs::remove_dir_all(tmp.path().join("Media/Films")).unwrap();
        fs::write(tmp.path().join("Media/Trip notes.txt"), "x").unwrap();
        worker.run(false, &CancellationToken::new()).await;
        let found: Vec<String> = store
            .search(&query("trip"))
            .await
            .unwrap()
            .entries
            .iter()
            .map(|e| e.path.to_string())
            .collect();
        assert_eq!(found, ["Media/Trip notes.txt"]);
    }

    #[tokio::test]
    async fn a_busy_server_holds_the_pass_until_shutdown() {
        let tmp = tempfile::tempdir().unwrap();
        let (mut worker, _) = worker(tmp.path()).await;
        worker.probe = Arc::new(Probe(AtomicBool::new(true)));
        let cancel = CancellationToken::new();
        cancel.cancel();
        assert!(!worker.wait_until_quiet(&cancel).await);
        assert_eq!(worker.signals.activity(), IndexActivity::Paused);
    }
}
