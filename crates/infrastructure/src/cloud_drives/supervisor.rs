//! Keeps one `rclone mount` process alive: restarts it with back-off when it
//! crashes, and stops it cleanly when asked or at shutdown.
//!
//! The loop is written against two small traits so tests can drive it with
//! fake processes and paused time.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::cloud_drives::{ProcessState, STABLE_RUN, restart_delay};
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;

/// How long a stopping process gets to exit on its own after its mount was
/// detached, before it is killed.
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// Starts the process and cleans up after it.
#[async_trait]
pub(crate) trait Launcher: Send + Sync + 'static {
    /// Spawns a fresh process, or says why it could not start.
    async fn launch(&self) -> Result<Box<dyn Process>, String>;
    /// Detaches whatever is left mounted (lazily); errors are ignored.
    async fn release(&self);
}

/// A running process.
#[async_trait]
pub(crate) trait Process: Send {
    /// Waits for it to end and says why it ended. Cancel-safe.
    async fn wait(&mut self) -> String;
    /// Kills it and reaps it.
    async fn kill(&mut self);
}

/// What the owner of a supervisor holds.
#[derive(Debug)]
pub(crate) struct Supervisor {
    /// Fired to stop for good: the mount is detached and the process stopped.
    pub cancel: CancellationToken,
    /// Set while an unmount is being tried, so an exit caused by it is not
    /// taken for a crash. Cleared again when the unmount is refused (busy).
    pub stop_requested: Arc<AtomicBool>,
    pub state: watch::Receiver<ProcessState>,
    pub task: tokio::task::JoinHandle<()>,
}

impl Supervisor {
    /// Starts supervising; `cancel` is usually a child of the server's
    /// shutdown token, so shutdown stops every mount.
    pub fn spawn(launcher: impl Launcher, cancel: CancellationToken) -> Self {
        let stop_requested = Arc::new(AtomicBool::new(false));
        let (tx, state) = watch::channel(ProcessState::Starting);
        let task = tokio::spawn(run(launcher, cancel.clone(), stop_requested.clone(), tx));
        Self {
            cancel,
            stop_requested,
            state,
            task,
        }
    }

    /// Stops for good and waits until the process is gone.
    pub async fn stop(self) {
        self.cancel.cancel();
        if let Err(e) = self.task.await {
            tracing::warn!(error = %e, "cloud drive supervisor ended abnormally");
        }
    }
}

async fn run(
    launcher: impl Launcher,
    cancel: CancellationToken,
    stop_requested: Arc<AtomicBool>,
    state: watch::Sender<ProcessState>,
) {
    let mut attempt = 0u32;
    loop {
        let reason = match launcher.launch().await {
            Ok(mut process) => {
                state.send_replace(ProcessState::Running);
                let started = tokio::time::Instant::now();
                tokio::select! {
                    () = cancel.cancelled() => {
                        // Detaching the mount makes rclone exit by itself.
                        launcher.release().await;
                        if tokio::time::timeout(EXIT_GRACE, process.wait()).await.is_err() {
                            process.kill().await;
                        }
                        break;
                    }
                    reason = process.wait() => {
                        if started.elapsed() >= STABLE_RUN {
                            attempt = 0;
                        }
                        reason
                    }
                }
            }
            Err(reason) => reason,
        };
        if stop_requested.load(Ordering::SeqCst) || cancel.is_cancelled() {
            break;
        }
        // A dead FUSE mount answers "transport endpoint is not connected"
        // until it is detached; rclone cannot mount over it.
        launcher.release().await;
        attempt = attempt.saturating_add(1);
        tracing::warn!(attempt, error = %reason, "cloud drive process ended; restarting");
        state.send_replace(ProcessState::Restarting {
            attempt,
            last_error: reason,
        });
        tokio::select! {
            () = cancel.cancelled() => break,
            () = tokio::time::sleep(restart_delay(attempt)) => {}
        }
    }
    launcher.release().await;
    state.send_replace(ProcessState::Stopped);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::collections::VecDeque;
    use std::sync::Mutex;

    use super::*;

    /// One scripted run: how long the process lives (`None`: until killed)
    /// and what it says when it ends.
    type Script = (Option<Duration>, &'static str);

    #[derive(Default)]
    struct Log {
        launches: Vec<tokio::time::Instant>,
        releases: usize,
        kills: usize,
    }

    #[derive(Clone)]
    struct FakeLauncher {
        script: Arc<Mutex<VecDeque<Script>>>,
        log: Arc<Mutex<Log>>,
        /// `wait` ignores the end of its run (a process that does not exit when its mount goes).
        stubborn: bool,
    }

    struct FakeProcess {
        lives: Option<Duration>,
        says: &'static str,
        log: Arc<Mutex<Log>>,
    }

    #[async_trait]
    impl Process for FakeProcess {
        async fn wait(&mut self) -> String {
            match self.lives {
                Some(d) => tokio::time::sleep(d).await,
                None => std::future::pending().await,
            }
            self.says.to_owned()
        }
        async fn kill(&mut self) {
            self.log.lock().unwrap().kills += 1;
        }
    }

    #[async_trait]
    impl Launcher for FakeLauncher {
        async fn launch(&self) -> Result<Box<dyn Process>, String> {
            self.log
                .lock()
                .unwrap()
                .launches
                .push(tokio::time::Instant::now());
            let (lives, says) = self.script.lock().unwrap().pop_front().unwrap_or((None, ""));
            Ok(Box::new(FakeProcess {
                lives: if self.stubborn { None } else { lives },
                says,
                log: self.log.clone(),
            }))
        }
        async fn release(&self) {
            self.log.lock().unwrap().releases += 1;
        }
    }

    fn launcher(script: &[Script]) -> FakeLauncher {
        FakeLauncher {
            script: Arc::new(Mutex::new(script.iter().copied().collect())),
            log: Arc::default(),
            stubborn: false,
        }
    }

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    #[tokio::test(start_paused = true)]
    async fn restarts_with_growing_back_off() {
        let l = launcher(&[
            (Some(secs(1)), "invalid_grant"),
            (Some(secs(1)), "invalid_grant"),
            (Some(secs(1)), "invalid_grant"),
        ]);
        let start = tokio::time::Instant::now();
        let mut sup = Supervisor::spawn(l.clone(), CancellationToken::new());
        // Crash 1 at t=1, restart after 1 s; crash 2 at t=3, restart after 2 s; crash 3 at t=6, after 4 s.
        sup.state
            .wait_for(|s| matches!(s, ProcessState::Restarting { attempt: 3, .. }))
            .await
            .unwrap();
        assert_eq!(
            *sup.state.borrow(),
            ProcessState::Restarting {
                attempt: 3,
                last_error: "invalid_grant".into()
            }
        );
        sup.state.wait_for(|s| *s == ProcessState::Running).await.unwrap();
        let launched: Vec<u64> = l
            .log
            .lock()
            .unwrap()
            .launches
            .iter()
            .map(|t| (*t - start).as_secs())
            .collect();
        assert_eq!(launched, [0, 2, 5, 10]);
        sup.stop().await;
    }

    #[tokio::test(start_paused = true)]
    async fn a_long_healthy_run_resets_the_back_off() {
        let l = launcher(&[
            (Some(secs(1)), "network down"),
            (Some(STABLE_RUN + secs(1)), "network down"),
        ]);
        let start = tokio::time::Instant::now();
        let mut sup = Supervisor::spawn(l.clone(), CancellationToken::new());
        sup.state
            .wait_for(|s| matches!(s, ProcessState::Restarting { attempt: 1, .. }))
            .await
            .unwrap();
        sup.state.wait_for(|s| *s == ProcessState::Running).await.unwrap();
        // Second crash after a healthy minute: attempt 1 again, so 1 s, not 2 s.
        sup.state
            .wait_for(|s| matches!(s, ProcessState::Restarting { attempt: 1, .. }))
            .await
            .unwrap();
        sup.state.wait_for(|s| *s == ProcessState::Running).await.unwrap();
        let last = *l.log.lock().unwrap().launches.last().unwrap();
        assert_eq!((last - start).as_secs(), 1 + 1 + 61 + 1);
        sup.stop().await;
    }

    #[tokio::test(start_paused = true)]
    async fn stop_detaches_and_waits_for_the_process() {
        let l = launcher(&[(Some(secs(1)), "unmounted")]);
        let sup = Supervisor::spawn(l.clone(), CancellationToken::new());
        let mut state = sup.state.clone();
        state.wait_for(|s| *s == ProcessState::Running).await.unwrap();
        sup.stop().await;
        assert_eq!(*state.borrow(), ProcessState::Stopped);
        let log = l.log.lock().unwrap();
        assert_eq!(log.launches.len(), 1, "no restart after a requested stop");
        assert_eq!(log.kills, 0, "it exited on its own once detached");
        assert!(log.releases >= 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_process_that_ignores_the_stop_is_killed() {
        let mut l = launcher(&[]);
        l.stubborn = true;
        let shutdown = CancellationToken::new();
        let sup = Supervisor::spawn(l.clone(), shutdown.child_token());
        let mut state = sup.state.clone();
        state.wait_for(|s| *s == ProcessState::Running).await.unwrap();
        let t0 = tokio::time::Instant::now();
        // Server shutdown reaches the supervisor through the child token.
        shutdown.cancel();
        sup.task.await.unwrap();
        assert_eq!(t0.elapsed(), EXIT_GRACE);
        assert_eq!(l.log.lock().unwrap().kills, 1);
    }

    #[tokio::test(start_paused = true)]
    async fn an_exit_during_an_unmount_is_not_a_crash() {
        let l = launcher(&[(Some(secs(1)), "unmounted by fusermount")]);
        let sup = Supervisor::spawn(l.clone(), CancellationToken::new());
        sup.stop_requested.store(true, Ordering::SeqCst);
        let mut state = sup.state.clone();
        state.wait_for(|s| *s == ProcessState::Stopped).await.unwrap();
        assert_eq!(l.log.lock().unwrap().launches.len(), 1);
        sup.task.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn cancel_during_back_off_stops_at_once() {
        let l = launcher(&[(Some(secs(1)), "boom")]);
        let mut sup = Supervisor::spawn(l.clone(), CancellationToken::new());
        sup.state
            .wait_for(|s| matches!(s, ProcessState::Restarting { .. }))
            .await
            .unwrap();
        let t0 = tokio::time::Instant::now();
        sup.stop().await;
        assert!(t0.elapsed() < secs(1));
        assert_eq!(l.log.lock().unwrap().launches.len(), 1);
    }
}
