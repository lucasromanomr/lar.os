//! Setting up Samba to load LarOS's include file: the `include =` line in
//! `smb.conf`, then a reload (or a restart when the server is down).

use lar_domain::DomainError;
use lar_domain::shares::{IncludeChange, SambaSetup};

use super::{Prepared, SharesCoordinator};

impl SharesCoordinator {
    /// True when Samba is installed and `smb.conf` does not load LarOS's file
    /// yet. A `smb.conf` that cannot be read counts as needing it, so the
    /// setup that follows reports the real problem.
    pub(in crate::shares) async fn needs_include(&self) -> bool {
        self.inner.service.installed().await && !self.inner.config.is_included().await.unwrap_or(false)
    }

    /// Writes the prepared include file, adds its `include =` line to
    /// `smb.conf` when missing, and makes Samba load the result: a reload, or
    /// a restart when the server cannot be reached. Hold the lock. Without
    /// Samba this is `Unavailable`.
    pub(in crate::shares) async fn set_up_include(
        &self,
        prepared: Prepared,
    ) -> Result<SambaSetup, DomainError> {
        if !prepared.installed {
            return Err(DomainError::Unavailable("samba"));
        }
        // Our file goes first, so Samba's check of smb.conf sees what it will include.
        let previous = self.install(&prepared.text).await?;
        let change = self.inner.config.add_include().await?;
        let changed = change == IncludeChange::Added;
        if changed {
            tracing::info!(
                include = self.config_path(),
                "added LarOS's include line to smb.conf"
            );
        }
        let service = &self.inner.service;
        let reloaded = match service.reload().await {
            Ok(()) => true,
            Err(reload) => match service.restart().await {
                Ok(()) => true,
                Err(restart) => {
                    tracing::warn!(%reload, %restart, "Samba could neither reload nor restart");
                    false
                }
            },
        };
        self.close_changed(previous, &prepared.text).await;
        Ok(SambaSetup { changed, reloaded })
    }
}
