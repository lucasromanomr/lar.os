//! Settings transfer adapters: the password seal and the database copy in and out.

mod password_sealer;
mod sqlite_settings_snapshot;

pub use password_sealer::PasswordSealer;
pub use sqlite_settings_snapshot::SqliteSettingsSnapshot;
