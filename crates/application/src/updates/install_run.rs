//! Records the Rust stages before handing the attempt to the detached installer.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::updates::{InstallOutcome, InstallProgress, InstallStep, PackageRef, Progress};

use super::UpdatesDeps;

#[derive(Debug)]
pub(super) struct InstallRun {
    pub(super) deps: UpdatesDeps,
    pub(super) state: InstallProgress,
}

impl InstallRun {
    pub(super) async fn record(&mut self, message: &str) -> Result<(), DomainError> {
        self.state.updated_at = self.deps.clock.now();
        self.deps.journal.record(&self.state, message).await
    }

    pub(super) async fn prepare(&mut self, package: &PackageRef) -> Result<(), DomainError> {
        let fetcher = self.deps.fetcher.clone();
        let archive = fetcher.fetch(package, self).await?;
        self.state.step = InstallStep::Prepare;
        self.record("Checksum verified; unpacking the release").await?;
        let dir = self.deps.unpacker.unpack(&archive, &package.top_dir).await?;
        self.state.step = InstallStep::Launch;
        self.record("Handing the verified release to the system installer")
            .await?;
        self.deps.installer.start(&dir, &self.state).await
    }

    pub(super) async fn fail(&mut self, error: DomainError) {
        let code = error.code().unwrap_or("update_install_failed");
        tracing::warn!(code, %error, "LarOS update failed");
        // Losing the systemd-run reply does not stop a unit that already started.
        if self.state.step == InstallStep::Launch
            && self.deps.journal.read().await.is_ok_and(|state| {
                state.is_some_and(|state| {
                    state.started_at == self.state.started_at
                        && (state.step > InstallStep::Launch || state.outcome != InstallOutcome::Running)
                })
            })
        {
            return;
        }
        self.state.outcome = InstallOutcome::Failed;
        self.state.finished_at = Some(self.deps.clock.now());
        if let Err(error) = self.record(&format!("Update failed ({code})")).await {
            tracing::warn!(%error, "could not record update failure");
        }
        self.deps.tracker.fail(code);
    }
}

#[async_trait]
impl Progress for InstallRun {
    async fn downloaded(&mut self, percent: u8) -> Result<(), DomainError> {
        self.state.download_percent = percent;
        self.record(&format!("Downloaded {percent}%")).await
    }

    async fn verifying(&mut self) -> Result<(), DomainError> {
        self.state.download_percent = 100;
        self.state.step = InstallStep::Verify;
        self.record("Download complete; verifying SHA-256 checksum").await
    }
}

impl Drop for InstallRun {
    fn drop(&mut self) {
        self.deps.tracker.finish_install();
    }
}
