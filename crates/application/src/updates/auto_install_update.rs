//! Use case: the background task's nightly install.

use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::updates::auto_install_due;
use time::OffsetDateTime;

use super::{InstallUpdate, PendingInstall, UpdatesDeps, status};

/// Use case: an install to run now, when the switch is on, the channel has a
/// newer version (by the last check) and it is 03:00 to 05:00 local time.
#[derive(Debug, Clone)]
pub struct AutoInstallUpdate {
    deps: UpdatesDeps,
    install: InstallUpdate,
}

impl AutoInstallUpdate {
    pub fn new(deps: UpdatesDeps) -> Self {
        let install = InstallUpdate::new(deps.clone());
        Self { deps, install }
    }

    /// `None` when nothing is due (or an install already runs).
    pub async fn execute(&self, now: SystemTime) -> Result<Option<PendingInstall>, DomainError> {
        if self.deps.feed.is_none() {
            return Ok(None);
        }
        let status = status::read(&self.deps).await?;
        if !status.auto_install || !status.update_available || status.state.is_installing() {
            return Ok(None);
        }
        let offset = self.deps.offset.offset().await?;
        let local = OffsetDateTime::from(now).to_offset(offset);
        if !auto_install_due(status.auto_install, status.update_available, local) {
            return Ok(None);
        }
        match self.install.execute().await {
            Ok((_, pending)) => Ok(Some(pending)),
            Err(e) if e.code() == Some("update_in_progress") => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::settings::SettingsPatch;

    use super::super::fakes::World;
    use super::*;

    /// 2026-12-10T06:30:00Z, 03:30 at UTC-3 (the fake machine's offset).
    const NIGHT: u64 = 1_796_884_200;

    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(secs)
    }

    fn world(auto: bool) -> World {
        let world = World::new("0.1.0");
        world.found(&[("v0.2.0", false)]);
        world.settings.save_now(SettingsPatch {
            auto_install_updates: Some(auto),
            ..SettingsPatch::default()
        });
        world
    }

    #[tokio::test]
    async fn installs_at_night_when_switched_on() {
        let world = world(true);
        let auto = AutoInstallUpdate::new(world.deps());
        let pending = auto.execute(at(NIGHT)).await.unwrap();
        pending.unwrap().run().await;
        assert_eq!(world.installer.started().len(), 1);
        // Already installing: nothing more.
        assert!(auto.execute(at(NIGHT + 60)).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn waits_for_the_night_and_the_switch() {
        let world = world(true);
        let auto = AutoInstallUpdate::new(world.deps());
        assert!(auto.execute(at(NIGHT + 3 * 3600)).await.unwrap().is_none());
        let off = super::super::fakes::World::new("0.1.0");
        off.found(&[("v0.2.0", false)]);
        assert!(
            AutoInstallUpdate::new(off.deps())
                .execute(at(NIGHT))
                .await
                .unwrap()
                .is_none()
        );
        assert!(world.installer.started().is_empty());
    }

    #[tokio::test]
    async fn nothing_newer_installs_nothing() {
        let world = World::new("0.2.0");
        world.found(&[("v0.2.0", false)]);
        world.settings.save_now(SettingsPatch {
            auto_install_updates: Some(true),
            ..SettingsPatch::default()
        });
        assert!(
            AutoInstallUpdate::new(world.deps())
                .execute(at(NIGHT))
                .await
                .unwrap()
                .is_none()
        );
    }
}
