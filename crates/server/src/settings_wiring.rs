//! The settings feature: preferences, wallpaper and time zone.

use std::sync::Arc;

use lar_api::settings::SettingsState;
use lar_application::settings::{GetSettings, GetWallpaper, UpdateSettings, UploadWallpaper};
use lar_infrastructure::settings::{HostTimezone, LocalWallpaperStore, SqliteSettingsStore};

use crate::config::Config;

/// Trial mode leaves the time zone of the machine alone.
pub fn build(config: &Config, settings_store: Arc<SqliteSettingsStore>) -> SettingsState {
    let wallpapers = Arc::new(LocalWallpaperStore::new(config.data_dir.join("wallpaper")));
    SettingsState {
        get: GetSettings::new(settings_store.clone()),
        update: {
            let update = UpdateSettings::new(
                settings_store.clone(),
                wallpapers.clone(),
                Arc::new(HostTimezone::system()),
            );
            if config.trial {
                update.lock_timezone()
            } else {
                update
            }
        },
        upload_wallpaper: UploadWallpaper::new(wallpapers.clone(), settings_store.clone()),
        get_wallpaper: GetWallpaper::new(settings_store.clone(), wallpapers),
    }
}
