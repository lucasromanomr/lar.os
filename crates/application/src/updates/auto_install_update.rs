//! Use case: the background task's nightly install.

use std::sync::Arc;
use std::time::SystemTime;

use lar_domain::DomainError;
use lar_domain::updates::auto_install_due;
use time::OffsetDateTime;

use super::{InstallUpdate, PendingInstall, UpdatesDeps, status};
use crate::backups::{Activity, BusyGuard};

/// Use case: an install to run now, when the switch is on, the channel has a
/// newer version (by the last check) and it is 03:00 to 05:00 local time.
#[derive(Debug, Clone)]
pub struct AutoInstallUpdate {
    deps: UpdatesDeps,
    install: InstallUpdate,
    backups: Arc<Activity>,
}

/// An automatic install that is due. No backup starts while [`Self::run`] prepares it, since the
/// restart at its end would cut the copy short.
#[derive(Debug)]
pub struct DueInstall {
    pending: PendingInstall,
    _no_backup: BusyGuard,
}

impl DueInstall {
    /// Downloads, verifies, unpacks and starts the installer.
    pub async fn run(self) {
        self.pending.run().await;
    }
}

impl AutoInstallUpdate {
    /// `backups` is what the backups feature is doing: a run or restore postpones the install.
    pub fn new(deps: UpdatesDeps, backups: Arc<Activity>) -> Self {
        let install = InstallUpdate::new(deps.clone());
        Self {
            deps,
            install,
            backups,
        }
    }

    /// `None` when nothing is due, an install or a backup already runs, or this version was
    /// tried before and did not work: only the person may try that one again.
    pub async fn execute(&self, now: SystemTime) -> Result<Option<DueInstall>, DomainError> {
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
        let last = self.deps.journal.read().await?;
        if let (Some(last), Some(latest)) = (last, &status.latest)
            && last.did_not_work(&latest.version)
        {
            return Ok(None);
        }
        let Ok(no_backup) = Activity::claim(&self.backups) else {
            return Ok(None);
        };
        match self.install.execute().await {
            Ok((_, pending)) => Ok(Some(DueInstall {
                pending,
                _no_backup: no_backup,
            })),
            Err(e) if e.code() == Some("update_in_progress") => Ok(None),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use lar_domain::settings::SettingsPatch;
    use lar_domain::updates::InstallOutcome;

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
        let auto = AutoInstallUpdate::new(world.deps(), Arc::default());
        let pending = auto.execute(at(NIGHT)).await.unwrap();
        pending.unwrap().run().await;
        assert_eq!(world.installer.started().len(), 1);
        // Already installing: nothing more.
        assert!(auto.execute(at(NIGHT + 60)).await.unwrap().is_none());
    }

    #[tokio::test]
    async fn waits_for_the_night_and_the_switch() {
        let world = world(true);
        let auto = AutoInstallUpdate::new(world.deps(), Arc::default());
        assert!(auto.execute(at(NIGHT + 3 * 3600)).await.unwrap().is_none());
        let off = super::super::fakes::World::new("0.1.0");
        off.found(&[("v0.2.0", false)]);
        assert!(
            AutoInstallUpdate::new(off.deps(), Arc::default())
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
            AutoInstallUpdate::new(world.deps(), Arc::default())
                .execute(at(NIGHT))
                .await
                .unwrap()
                .is_none()
        );
    }

    #[tokio::test]
    async fn a_version_that_was_rolled_back_is_not_tried_again() {
        let world = world(true);
        let auto = AutoInstallUpdate::new(world.deps(), Arc::default());
        auto.execute(at(NIGHT)).await.unwrap().unwrap().run().await;
        let journal = world.deps().journal;
        let mut last = journal.read().await.unwrap().unwrap();
        last.outcome = InstallOutcome::RolledBack;
        journal.record(&last, "rolled back").await.unwrap();
        assert!(auto.execute(at(NIGHT + 600)).await.unwrap().is_none());
        // A newer release is worth a try, and so is the same one when the person asks.
        assert!(InstallUpdate::new(world.deps()).execute().await.is_ok());
        journal.record(&last, "rolled back").await.unwrap();
        world.found(&[("v0.2.1", false)]);
        assert!(auto.execute(at(NIGHT + 1200)).await.unwrap().is_some());
    }

    #[tokio::test]
    async fn waits_for_a_backup_and_keeps_new_ones_out() {
        let world = world(true);
        let backups = Arc::<Activity>::default();
        let auto = AutoInstallUpdate::new(world.deps(), backups.clone());
        let running = Activity::claim(&backups).unwrap();
        assert!(auto.execute(at(NIGHT)).await.unwrap().is_none());
        drop(running);
        let due = auto.execute(at(NIGHT + 600)).await.unwrap().unwrap();
        assert!(backups.is_busy());
        due.run().await;
        assert!(!backups.is_busy());
    }
}
