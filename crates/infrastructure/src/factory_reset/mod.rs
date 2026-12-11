//! Factory reset adapters: the pending-reset marker in the data folder, the
//! boot step that moves the old state into a backup, and the restart signal.

mod data_dir_reset;
mod restart_signal;

pub use data_dir_reset::{BACKUPS_DIR, DataDirReset, apply_pending};
pub use restart_signal::{RESTART_EXIT_CODE, RestartSignal};
