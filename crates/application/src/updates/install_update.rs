//! Use case: reserve an install and hand it to the background worker.

use lar_domain::DomainError;
use lar_domain::updates::{
    InstallOutcome, InstallProgress, InstallStep, PackageRef, UpdateError, UpdateState,
};

use super::install_run::InstallRun;
use super::{UpdateStatus, UpdatesDeps, status};

/// Reserves the one install slot and gives back the work to run in the background.
#[derive(Debug, Clone)]
pub struct InstallUpdate {
    deps: UpdatesDeps,
}

/// An install that holds the slot; [Self::run] does the work.
#[derive(Debug)]
pub struct PendingInstall {
    run: InstallRun,
    package: PackageRef,
}

impl InstallUpdate {
    /// Builds the use case from the updater's shared ports.
    pub fn new(deps: UpdatesDeps) -> Self {
        Self { deps }
    }

    /// Validates and records the request before the background work begins.
    pub async fn execute(&self) -> Result<(UpdateStatus, PendingInstall), DomainError> {
        self.deps.feed()?;
        let mut before = status::read(&self.deps).await?;
        if before.state.is_installing() {
            return Err(UpdateError::in_progress());
        }
        let latest = before
            .latest
            .as_ref()
            .filter(|_| before.update_available)
            .ok_or_else(UpdateError::not_available)?;
        let package = PackageRef::for_upgrade(latest, &self.deps.arch, &self.deps.current)?;
        self.deps.installer.ensure_installable().await?;
        self.deps.tracker.begin_install()?;
        let now = self.deps.clock.now();
        let mut run = InstallRun {
            deps: self.deps.clone(),
            state: InstallProgress {
                started_at: now,
                updated_at: now,
                from: Some(self.deps.current.clone()),
                to: Some(package.version.clone()),
                step: InstallStep::Download,
                download_percent: 0,
                rollback_from: None,
                outcome: InstallOutcome::Running,
                finished_at: None,
            },
        };
        // Recheck under the reservation in case another request handed off to systemd.
        if self.deps.journal.read().await?.is_some_and(|mut previous| {
            previous.reconcile(false, now);
            previous.outcome == InstallOutcome::Running
        }) {
            return Err(UpdateError::in_progress());
        }
        run.record("Downloading the release archive").await?;
        before.state = UpdateState::Downloading;
        before.progress = Some(0.0);
        before.error_code = None;
        before.retry_at = None;
        Ok((before, PendingInstall { run, package }))
    }
}

impl PendingInstall {
    /// Downloads, verifies, unpacks and starts the installer.
    pub async fn run(mut self) {
        if let Err(e) = self.run.prepare(&self.package).await {
            self.run.fail(e).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::updates::UpdateState;

    use super::super::GetUpdateStatus;
    use super::super::fakes::World;
    use super::*;

    async fn state(world: &World) -> UpdateStatus {
        GetUpdateStatus::new(world.deps()).execute().await.unwrap()
    }

    #[tokio::test]
    async fn downloads_unpacks_and_starts_the_installer() {
        let world = World::new("0.1.0");
        world.found(&[("v0.2.0", false)]);
        let (s, pending) = InstallUpdate::new(world.deps()).execute().await.unwrap();
        assert_eq!(s.state, UpdateState::Downloading);
        assert_eq!(s.progress, Some(0.0));
        pending.run().await;
        assert_eq!(world.packages.fetched(), ["lar-0.2.0-aarch64.tar.gz"]);
        assert_eq!(world.installer.started(), ["/updates/lar-0.2.0-aarch64"]);
        assert_eq!(state(&world).await.state, UpdateState::Installing);
    }

    #[tokio::test]
    async fn only_one_install_at_a_time() {
        let world = World::new("0.1.0");
        world.found(&[("v0.2.0", false)]);
        let install = InstallUpdate::new(world.deps());
        let (_, pending) = install.execute().await.unwrap();
        assert_eq!(
            install.execute().await.unwrap_err().code(),
            Some("update_in_progress")
        );
        drop(pending);
    }

    #[tokio::test]
    async fn nothing_newer_is_not_available() {
        let world = World::new("0.2.0");
        world.found(&[("v0.2.0", false)]);
        let err = InstallUpdate::new(world.deps()).execute().await.unwrap_err();
        assert_eq!(err.code(), Some("update_not_available"));
    }

    #[tokio::test]
    async fn a_development_run_downloads_nothing() {
        let world = World::new("0.1.0");
        world.found(&[("v0.2.0", false)]);
        world.installer.refuse();
        let err = InstallUpdate::new(world.deps()).execute().await.unwrap_err();
        assert_eq!(err.code(), Some("update_not_installable"));
        assert!(world.packages.fetched().is_empty());
        assert_eq!(state(&world).await.state, UpdateState::Idle);
    }

    #[tokio::test]
    async fn a_bad_checksum_fails_before_installing() {
        let world = World::new("0.1.0");
        world.found(&[("v0.2.0", false)]);
        world.packages.corrupt();
        let (_, pending) = InstallUpdate::new(world.deps()).execute().await.unwrap();
        pending.run().await;
        let s = state(&world).await;
        assert_eq!(
            (s.state, s.error_code),
            (UpdateState::Failed, Some("update_checksum_mismatch"))
        );
        assert!(world.installer.started().is_empty());
        // The slot is free again.
        InstallUpdate::new(world.deps()).execute().await.unwrap();
    }

    #[tokio::test]
    async fn off_without_a_repository() {
        let world = World::new("0.1.0");
        let err = InstallUpdate::new(world.disabled()).execute().await.unwrap_err();
        assert_eq!(err.code(), Some("updates_disabled"));
    }
}
