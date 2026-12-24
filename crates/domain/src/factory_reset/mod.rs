//! Factory reset: forget everything LarOS set up (accounts, settings, apps,
//! shares, links) while keeping the user's files. The old state is moved
//! aside as a backup before anything is erased.

mod reset_stager;
mod server_restart;

pub use reset_stager::{BackupName, OldState, ResetStager};
pub use server_restart::ServerRestart;
