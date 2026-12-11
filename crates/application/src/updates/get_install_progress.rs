//! Use case: recover the last install and its log, even after a restart.

use lar_domain::DomainError;
use lar_domain::updates::{InstallLogLine, InstallProgress, Version};

use super::UpdatesDeps;

/// Reads the most recent attempt and the tail of its action log.
#[derive(Debug, Clone)]
pub struct GetInstallProgress {
    deps: UpdatesDeps,
}

impl GetInstallProgress {
    /// Uses the same journal and tracker as the installer.
    pub fn new(deps: UpdatesDeps) -> Self {
        Self { deps }
    }

    /// Version of the binary serving this request.
    pub fn current_version(&self) -> &Version {
        &self.deps.current
    }

    /// Returns no attempt until an install has been requested.
    pub async fn execute(&self) -> Result<Option<(InstallProgress, Vec<InstallLogLine>)>, DomainError> {
        let Some(state) = snapshot(&self.deps).await? else {
            return Ok(None);
        };
        let lines = self.deps.journal.lines(state.started_at).await?;
        Ok(Some((state, lines)))
    }
}

pub(super) async fn snapshot(deps: &UpdatesDeps) -> Result<Option<InstallProgress>, DomainError> {
    let preparing = deps.tracker.snapshot().state.is_installing();
    let mut state = deps.journal.read().await?;
    if let Some(state) = state.as_mut() {
        let preparing = preparing || deps.tracker.snapshot().state.is_installing();
        state.reconcile(preparing, deps.clock.now());
    }
    Ok(state)
}
