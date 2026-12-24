//! Composition of LarOS's own updates: the GitHub feed, the package adapters,
//! the use cases, and the loop that checks every 30 minutes and installs at night.

use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use lar_api::updates::UpdatesState;
use lar_application::updates::{
    AutoInstallUpdate, CheckForUpdates, GetInstallProgress, GetUpdateStatus, InstallUpdate, UpdateTracker,
    UpdatesDeps,
};
use lar_domain::DomainError;
use lar_domain::settings::SettingsStore;
use lar_domain::updates::{ReleaseFeed, UpdateRepo, Version, arch_name};
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::power::DateOffset;
use lar_infrastructure::updates::{
    FileInstallJournal, GithubReleaseFeed, HttpPackageFetcher, SystemdInstaller, TarPackageUnpacker,
};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

/// First check after start, once the network is surely up.
pub const FIRST_CHECK: Duration = Duration::from_secs(2 * 60);
/// Between two checks of GitHub.
pub const CHECK_EVERY: Duration = Duration::from_secs(30 * 60);
/// Between two looks at the night window; no network involved.
pub const LOOK_EVERY: Duration = Duration::from_secs(10 * 60);

/// The feature's state and its loop (an empty task when updates are off).
pub fn build(
    repo: Option<&UpdateRepo>,
    data_dir: &Path,
    web_dir: &Path,
    settings: Arc<dyn SettingsStore>,
    backups: Arc<lar_application::backups::Activity>,
    shutdown: CancellationToken,
) -> anyhow::Result<(UpdatesState, JoinHandle<()>)> {
    let feed = match repo {
        Some(repo) => Some(Arc::new(GithubReleaseFeed::new(repo)?) as Arc<dyn ReleaseFeed>),
        None => None,
    };
    let enabled = feed.is_some();
    let dir = data_dir.join("updates");
    let deps = UpdatesDeps {
        feed,
        web: lar_infrastructure::updates::WebDirectory::system(web_dir, env!("CARGO_PKG_VERSION"))
            .map(|web| Arc::new(web) as Arc<dyn lar_domain::updates::WebInstaller>),
        fetcher: Arc::new(HttpPackageFetcher::new(dir.clone())?),
        journal: Arc::new(FileInstallJournal::new(dir)),
        unpacker: Arc::new(TarPackageUnpacker),
        installer: Arc::new(SystemdInstaller::system()),
        settings,
        clock: Arc::new(SystemClock),
        offset: Arc::new(DateOffset::system()),
        tracker: UpdateTracker::default(),
        current: Version::parse(env!("CARGO_PKG_VERSION"))?,
        arch: arch_name(std::env::consts::ARCH)
            .unwrap_or(std::env::consts::ARCH)
            .to_owned(),
    };
    let state = UpdatesState {
        status: GetUpdateStatus::new(deps.clone()),
        check: CheckForUpdates::new(deps.clone()),
        progress: GetInstallProgress::new(deps.clone()),
        web: lar_application::updates::InstallWeb::new(deps.clone()),
        install: InstallUpdate::new(deps.clone()),
    };
    if !enabled {
        tracing::info!("updates are off: LAR_UPDATE_REPO is empty");
        return Ok((state, tokio::spawn(async {})));
    }
    let check = state.check.clone();
    let auto = AutoInstallUpdate::new(deps, backups);
    let task = tokio::spawn(run(
        move || {
            let check = check.clone();
            async move { log_check(check.execute().await.map(|_| ())) }
        },
        move || {
            let auto = auto.clone();
            async move {
                match auto.execute(SystemTime::now()).await {
                    Ok(Some(due)) => due.run().await,
                    Ok(None) => {}
                    Err(e) => tracing::warn!(error = %e, "automatic update not started"),
                }
            }
        },
        shutdown,
    ));
    Ok((state, task))
}

fn log_check(result: Result<(), DomainError>) {
    match result {
        Ok(()) => {}
        // A user's install is running, or GitHub is down (already logged).
        Err(e) => tracing::debug!(error = %e, "background update check skipped"),
    }
}

/// Checks after [`FIRST_CHECK`] and then every [`CHECK_EVERY`]; looks at the
/// automatic install every [`LOOK_EVERY`], so the 03:00–05:00 window is never
/// stepped over between two checks. Ends when `shutdown` fires, also during
/// an install (the next start begins again).
async fn run<C, CF, A, AF>(check: C, auto: A, shutdown: CancellationToken)
where
    C: Fn() -> CF,
    CF: Future<Output = ()>,
    A: Fn() -> AF,
    AF: Future<Output = ()>,
{
    tokio::select! {
        () = shutdown.cancelled() => return,
        () = tokio::time::sleep(FIRST_CHECK) => {}
    }
    let mut last_check: Option<Instant> = None;
    loop {
        if last_check.is_none_or(|at| at.elapsed() >= CHECK_EVERY) {
            last_check = Some(Instant::now());
            tokio::select! {
                () = shutdown.cancelled() => return,
                () = check() => {}
            }
        }
        tokio::select! {
            () = shutdown.cancelled() => return,
            () = auto() => {}
        }
        tokio::select! {
            () = shutdown.cancelled() => return,
            () = tokio::time::sleep(LOOK_EVERY) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[tokio::test(start_paused = true)]
    async fn checks_after_two_minutes_then_every_thirty_minutes() {
        let checks = Arc::new(AtomicUsize::new(0));
        let looks = Arc::new(AtomicUsize::new(0));
        let (c, l) = (checks.clone(), looks.clone());
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(run(
            move || {
                c.fetch_add(1, Ordering::SeqCst);
                async {}
            },
            move || {
                l.fetch_add(1, Ordering::SeqCst);
                async {}
            },
            shutdown.clone(),
        ));
        tokio::time::sleep(FIRST_CHECK - Duration::from_secs(1)).await;
        assert_eq!(checks.load(Ordering::SeqCst), 0);
        tokio::time::sleep(Duration::from_secs(2)).await;
        assert_eq!(
            (checks.load(Ordering::SeqCst), looks.load(Ordering::SeqCst)),
            (1, 1)
        );
        // Two more looks at the night window before the next network check.
        tokio::time::sleep(CHECK_EVERY - LOOK_EVERY - Duration::from_secs(2)).await;
        assert_eq!(
            (checks.load(Ordering::SeqCst), looks.load(Ordering::SeqCst)),
            (1, 2)
        );
        tokio::time::sleep(LOOK_EVERY + Duration::from_secs(2)).await;
        assert_eq!(checks.load(Ordering::SeqCst), 2);
        shutdown.cancel();
        task.await.unwrap();
    }

    #[tokio::test(start_paused = true)]
    async fn stops_during_a_long_install() {
        let shutdown = CancellationToken::new();
        let task = tokio::spawn(run(
            || async {},
            || tokio::time::sleep(Duration::from_secs(24 * 3600)),
            shutdown.clone(),
        ));
        tokio::time::sleep(FIRST_CHECK + Duration::from_secs(5)).await;
        shutdown.cancel();
        task.await.unwrap();
    }
}
