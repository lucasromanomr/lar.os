//! Use case: download, verify, unpack and hand the newest version to the installer.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::updates::{PackageRef, UpdateError};

use super::{UpdateStatus, UpdatesDeps, status};

/// Use case: reserves the one install slot and gives back the work to run in
/// the background, so the request answers at once.
#[derive(Debug, Clone)]
pub struct InstallUpdate {
    deps: UpdatesDeps,
}

/// An install that holds the slot; [`PendingInstall::run`] does the work.
#[derive(Debug)]
pub struct PendingInstall {
    deps: UpdatesDeps,
    package: PackageRef,
}

impl InstallUpdate {
    pub fn new(deps: UpdatesDeps) -> Self {
        Self { deps }
    }

    /// Refuses with `updates_disabled`, `update_in_progress`,
    /// `update_not_available`, `update_package_missing` or
    /// `update_not_installable` before anything is downloaded.
    pub async fn execute(&self) -> Result<(UpdateStatus, PendingInstall), DomainError> {
        self.deps.feed()?;
        let before = status::read(&self.deps).await?;
        if before.state.is_installing() {
            return Err(UpdateError::in_progress());
        }
        let latest = match before.latest {
            Some(release) if before.update_available => release,
            _ => return Err(UpdateError::not_available()),
        };
        let package = PackageRef::for_release(&latest, &self.deps.arch)?;
        self.deps.installer.ensure_installable().await?;
        self.deps.tracker.begin_install(self.deps.clock.now())?;
        let pending = PendingInstall {
            deps: self.deps.clone(),
            package,
        };
        Ok((status::read(&self.deps).await?, pending))
    }
}

impl PendingInstall {
    /// Downloads, verifies, unpacks and starts the installer. Failures end in
    /// the `failed` state with their code; nothing installed is touched before
    /// the installer starts.
    pub async fn run(self) {
        let version = self.package.version.to_string();
        tracing::info!(%version, "installing LarOS update");
        if let Err(e) = self.steps().await {
            let code = e.code().unwrap_or("update_install_failed");
            tracing::warn!(%version, code, error = %e, "LarOS update failed");
            self.deps.tracker.fail(code);
        }
    }

    async fn steps(&self) -> Result<(), DomainError> {
        let tracker = self.deps.tracker.clone();
        let progress: Arc<lar_domain::updates::Progress> = Arc::new(move |share| tracker.set_progress(share));
        let archive = self.deps.fetcher.fetch(&self.package, progress.as_ref()).await?;
        let dir = self.deps.unpacker.unpack(&archive, &self.package.top_dir).await?;
        self.deps.tracker.installing(self.deps.clock.now());
        self.deps.installer.start(&dir).await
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
