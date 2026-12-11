//! The file index's adapters: the SQLite store with its FTS5 search, the folder scanner, the
//! busy probe and the pass's signals.

mod local_folder_scanner;
mod proc_busy_probe;
mod search;
mod signals;
mod sqlite_file_index;
#[cfg(test)]
mod tests;

pub use local_folder_scanner::LocalFolderScanner;
pub use proc_busy_probe::ProcBusyProbe;
pub use signals::IndexSignals;
pub use sqlite_file_index::SqliteFileIndex;
