//! Settings transfer: LarOS's settings as one password-protected file, to move them to another
//! machine or keep them aside, and back.

mod password;
mod ports;

pub use password::TransferPassword;
pub use ports::{ImportReport, SettingsSealer, SettingsSnapshot};

/// Largest settings file accepted. A real one is a few hundred kilobytes.
pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
