use std::sync::Arc;

use futures_util::lock::Mutex;
use lar_domain::DomainError;
use lar_domain::settings::{
    Settings, SettingsPatch, SettingsStore, SystemTimezone, Wallpaper, WallpaperStore,
};

/// Use case: change some settings. Checks everything first, so either the
/// whole patch is saved or nothing is.
#[derive(Clone)]
pub struct UpdateSettings {
    store: Arc<dyn SettingsStore>,
    wallpapers: Arc<dyn WallpaperStore>,
    timezone: Arc<dyn SystemTimezone>,
    /// Serializes "save the zone, then apply it to the machine", so two
    /// concurrent changes cannot leave the machine on a zone other than the saved one.
    timezone_lock: Arc<Mutex<()>>,
    /// Trial mode: the machine's zone belongs to the previous installation, so changing it is refused.
    timezone_locked: bool,
}

impl std::fmt::Debug for UpdateSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UpdateSettings").finish_non_exhaustive()
    }
}

impl UpdateSettings {
    pub fn new(
        store: Arc<dyn SettingsStore>,
        wallpapers: Arc<dyn WallpaperStore>,
        timezone: Arc<dyn SystemTimezone>,
    ) -> Self {
        Self {
            store,
            wallpapers,
            timezone,
            timezone_lock: Arc::default(),
            timezone_locked: false,
        }
    }

    /// Refuses any change of time zone with `DomainError::TrialMode`, except
    /// to the zone the machine already runs on, which is saved without
    /// touching the machine; every other field still saves. Used in trial mode
    /// (`LAR_TRIAL`), where the zone is machine-wide state the previous installation depends on.
    pub fn lock_timezone(mut self) -> Self {
        self.timezone_locked = true;
        self
    }

    pub async fn execute(&self, patch: SettingsPatch) -> Result<Settings, DomainError> {
        // Trial mode: a zone is kept only when the machine already runs on it
        // (or it is the one saved), so it is saved but never applied.
        let mut apply_zone = true;
        if self.timezone_locked
            && let Some(zone) = &patch.timezone
        {
            let unchanged = *zone == self.store.load().await?.timezone
                || self.timezone.current().await?.as_ref() == Some(zone);
            if !unchanged {
                return Err(DomainError::TrialMode);
            }
            apply_zone = false;
        }
        if let Some(zone) = &patch.timezone
            && !self.timezone.exists(zone).await?
        {
            return Err(DomainError::Invalid(format!("unknown time zone {zone}")));
        }
        if patch.wallpaper == Some(Wallpaper::Custom) && !self.wallpapers.exists().await? {
            return Err(DomainError::Invalid(
                "upload a wallpaper before choosing it".into(),
            ));
        }
        if patch.timezone.is_none() || !apply_zone {
            return self.store.save(&patch).await;
        }

        // An async lock: held across the awaits below on purpose, never blocks a thread.
        let _guard = self.timezone_lock.lock().await;
        let saved = self.store.save(&patch).await?;
        // The setting is saved either way; the machine follows when it can.
        if let Err(e) = self.timezone.apply(&saved.timezone).await {
            tracing::warn!(zone = %saved.timezone, error = %e, "could not apply the time zone to the system");
        }
        Ok(saved)
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::settings::{Accent, ServerName, Theme, Timezone};

    use super::super::fakes::{FakeTimezone, MemorySettings, MemoryWallpaper};
    use super::*;

    fn setup(
        zone: FakeTimezone,
    ) -> (
        UpdateSettings,
        Arc<MemorySettings>,
        Arc<FakeTimezone>,
        Arc<MemoryWallpaper>,
    ) {
        let store = Arc::new(MemorySettings::default());
        let wallpapers = Arc::new(MemoryWallpaper::default());
        let zone = Arc::new(zone);
        let use_case = UpdateSettings::new(store.clone(), wallpapers.clone(), zone.clone());
        (use_case, store, zone, wallpapers)
    }

    #[tokio::test]
    async fn saves_the_fields_sent_and_keeps_the_rest() {
        let (update, store, zone, _) = setup(FakeTimezone::default());
        let saved = update
            .execute(SettingsPatch {
                name: Some(ServerName::parse("Casa").unwrap()),
                accent: Some(Accent::Green),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();
        assert_eq!(saved.name.as_str(), "Casa");
        assert_eq!(saved.accent, Accent::Green);
        assert_eq!(saved.theme, Theme::Auto);
        assert_eq!(store.current(), saved);
        assert!(zone.applied().is_empty(), "no zone in the patch, nothing applied");
    }

    #[tokio::test]
    async fn unknown_zone_saves_nothing() {
        let (update, store, zone, _) = setup(FakeTimezone::knowing(&["UTC"]));
        let err = update
            .execute(SettingsPatch {
                name: Some(ServerName::parse("Casa").unwrap()),
                timezone: Some(Timezone::parse("Mars/Olympus").unwrap()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert_eq!(store.current(), Settings::default());
        assert_eq!(store.saves(), 0);
        assert!(zone.applied().is_empty());
    }

    #[tokio::test]
    async fn custom_wallpaper_needs_an_upload_first() {
        let (update, store, _, wallpapers) = setup(FakeTimezone::default());
        let patch = SettingsPatch {
            wallpaper: Some(Wallpaper::Custom),
            ..SettingsPatch::default()
        };
        let err = update.execute(patch.clone()).await.unwrap_err();
        assert!(matches!(err, DomainError::Invalid(_)), "{err:?}");
        assert_eq!(store.saves(), 0);

        wallpapers.put(b"\x89PNG\r\n\x1a\n");
        let saved = update.execute(patch).await.unwrap();
        assert_eq!(saved.wallpaper, Wallpaper::Custom);
    }

    #[tokio::test]
    async fn applies_a_new_zone_to_the_machine() {
        let (update, store, zone, _) = setup(FakeTimezone::knowing(&["America/Sao_Paulo"]));
        let tz = Timezone::parse("America/Sao_Paulo").unwrap();
        update
            .execute(SettingsPatch {
                timezone: Some(tz.clone()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();
        assert_eq!(store.current().timezone, tz);
        assert_eq!(zone.applied(), ["America/Sao_Paulo"]);
    }

    #[tokio::test]
    async fn failing_to_apply_the_zone_still_saves_it() {
        let (update, store, zone, _) = setup(FakeTimezone::knowing(&["Europe/Lisbon"]).failing());
        let tz = Timezone::parse("Europe/Lisbon").unwrap();
        let saved = update
            .execute(SettingsPatch {
                timezone: Some(tz.clone()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();
        assert_eq!(saved.timezone, tz);
        assert_eq!(store.current().timezone, tz);
        assert_eq!(zone.applied(), ["Europe/Lisbon"]);
    }

    #[tokio::test]
    async fn a_locked_zone_refuses_a_change_and_saves_nothing() {
        let (update, store, zone, _) = setup(FakeTimezone::knowing(&["Asia/Tokyo"]));
        let update = update.lock_timezone();
        let err = update
            .execute(SettingsPatch {
                name: Some(ServerName::parse("Casa").unwrap()),
                timezone: Some(Timezone::parse("Asia/Tokyo").unwrap()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::TrialMode), "{err:?}");
        assert_eq!(store.saves(), 0);
        assert!(zone.applied().is_empty());
    }

    #[tokio::test]
    async fn a_locked_zone_still_saves_other_fields_and_the_same_zone() {
        let (update, store, zone, _) = setup(FakeTimezone::default());
        let update = update.lock_timezone();
        let current = store.current().timezone;
        let saved = update
            .execute(SettingsPatch {
                accent: Some(Accent::Green),
                timezone: Some(current.clone()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();
        assert_eq!(saved.accent, Accent::Green);
        assert_eq!(saved.timezone, current);
        assert!(zone.applied().is_empty(), "the machine's zone is left alone");
    }

    #[tokio::test]
    async fn a_locked_zone_accepts_the_machine_zone_without_applying_it() {
        let (update, store, zone, _) = setup(FakeTimezone::default().running("America/Sao_Paulo"));
        let update = update.lock_timezone();
        let tz = Timezone::parse("America/Sao_Paulo").unwrap();
        let saved = update
            .execute(SettingsPatch {
                name: Some(ServerName::parse("Casa").unwrap()),
                timezone: Some(tz.clone()),
                ..SettingsPatch::default()
            })
            .await
            .unwrap();
        assert_eq!(saved.timezone, tz);
        assert_eq!(store.current().timezone, tz);
        assert!(zone.applied().is_empty(), "the machine's zone is left alone");
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 4)]
    async fn concurrent_zone_changes_leave_the_machine_on_the_saved_zone() {
        let zones = ["Europe/Lisbon", "Asia/Tokyo", "America/Sao_Paulo", "Africa/Cairo"];
        let (update, store, zone, _) = setup(FakeTimezone::knowing(&zones).slow());
        let mut tasks = Vec::new();
        for round in 0..8 {
            for z in zones {
                let update = update.clone();
                let tz = Timezone::parse(z).unwrap();
                tasks.push(tokio::spawn(async move {
                    let patch = SettingsPatch {
                        timezone: Some(tz),
                        reduce_transparency: Some(round % 2 == 0),
                        ..SettingsPatch::default()
                    };
                    update.execute(patch).await.unwrap();
                }));
            }
        }
        for t in tasks {
            t.await.unwrap();
        }
        let last_applied = zone.applied().last().cloned().unwrap();
        assert_eq!(last_applied, store.current().timezone.as_str());
    }
}
