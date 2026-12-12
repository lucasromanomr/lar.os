//! Manual interface update or restore, serialized with the full updater.

use lar_domain::DomainError;
use lar_domain::updates::{InstallOutcome, UpdateError, web_offer};

use super::{UpdateTracker, UpdatesDeps};

/// Changes the served interface without restarting the server.
#[derive(Debug, Clone)]
pub struct InstallWeb(UpdatesDeps);

struct Slot<'a>(&'a UpdateTracker);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.finish_install();
    }
}

impl InstallWeb {
    /// Uses the regular updater's feed, channel, journal and reservation.
    pub fn new(deps: UpdatesDeps) -> Self {
        Self(deps)
    }

    /// Only a published revision for this server or the local original (zero) is allowed.
    pub async fn execute(&self, revision: u32) -> Result<(), DomainError> {
        let deps = &self.0;
        deps.feed()?;
        let web = deps
            .web
            .as_ref()
            .ok_or_else(|| UpdateError::not_installable("no bundled web directory"))?;
        deps.tracker.begin_install()?;
        let _slot = Slot(&deps.tracker);
        if deps.journal.read().await?.is_some_and(|mut s| {
            s.reconcile(false, deps.clock.now());
            s.outcome == InstallOutcome::Running
        }) {
            return Err(UpdateError::in_progress());
        }
        let installed = web.revision().await?;
        if revision == 0 && installed > 0 {
            return web.restore().await;
        }
        let channel = deps.settings.load().await?.update_channel;
        let (_, package) = deps
            .tracker
            .snapshot()
            .latest
            .for_channel(channel)
            .and_then(|release| web_offer(release, &deps.current, installed))
            .filter(|(offer, _)| *offer == revision)
            .ok_or_else(UpdateError::not_available)?;
        web.install(revision, &package).await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::super::fakes::World;
    use super::*;
    use async_trait::async_trait;
    use lar_domain::updates::{PackageRef, WebInstaller};

    struct Installed;

    #[async_trait]
    impl WebInstaller for Installed {
        async fn revision(&self) -> Result<u32, DomainError> {
            Ok(2)
        }
        async fn restore(&self) -> Result<(), DomainError> {
            Ok(())
        }
        async fn install(&self, _: u32, _: &PackageRef) -> Result<(), DomainError> {
            Err(UpdateError::package_invalid("unexpected install"))
        }
    }

    #[tokio::test]
    async fn shares_the_full_install_slot_and_releases_it_on_refusal_and_restore() {
        let mut deps = World::new("1.0.0").deps();
        deps.web = Some(Arc::new(Installed));
        let web = InstallWeb::new(deps.clone());
        deps.tracker.begin_install().unwrap();
        assert_eq!(
            web.execute(0).await.unwrap_err().code(),
            Some("update_in_progress")
        );
        deps.tracker.finish_install();
        assert_eq!(
            web.execute(3).await.unwrap_err().code(),
            Some("update_not_available")
        );
        web.execute(0).await.unwrap();
        deps.tracker.begin_install().unwrap();
    }
}
