//! Automations kept in SQLite.

mod codec;
mod sqlite_automation_store;
mod volume_archive;

pub use sqlite_automation_store::SqliteAutomationStore;
pub use volume_archive::LocalArchiver;
