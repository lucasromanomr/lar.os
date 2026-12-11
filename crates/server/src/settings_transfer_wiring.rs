//! Composition of the settings transfer: the database copy, the password seal and the restart.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use lar_api::settings_transfer::SettingsTransferState;
use lar_application::settings_transfer::{ExportSettings, ImportSettings};
use lar_domain::factory_reset::ServerRestart;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::settings_transfer::{PasswordSealer, SqliteSettingsSnapshot};

/// The feature's state. Temporary copies go to `<data>/cache/settings-transfer`.
pub fn build(db: SqlitePool, data_dir: &Path, restart: Arc<dyn ServerRestart>) -> SettingsTransferState {
    let snapshot = Arc::new(SqliteSettingsSnapshot::new(
        db,
        data_dir.join("cache").join("settings-transfer"),
    ));
    let sealer = Arc::new(PasswordSealer);
    SettingsTransferState {
        export: ExportSettings::new(snapshot.clone(), sealer.clone()),
        import: ImportSettings::new(snapshot, sealer, restart),
        restart_delay: Duration::from_secs(1),
    }
}
