//! Adapters of the two-factor feature: TOTP and recovery codes, and their SQLite rows.

mod sqlite_two_factor_store;
mod totp_codes;

pub use sqlite_two_factor_store::SqliteTwoFactorStore;
pub use totp_codes::TotpCodes;
