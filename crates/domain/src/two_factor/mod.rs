//! Two-factor sign-in: a time-based code from an authenticator app (TOTP) asked after the
//! password, with single-use recovery codes for a lost phone.

mod one_time_codes;
mod totp_secret;
mod two_factor_store;

pub use one_time_codes::OneTimeCodes;
pub use totp_secret::TotpSecret;
pub use two_factor_store::{TotpRecord, TwoFactorStore};

/// How many recovery codes a user gets each time they are made.
pub const RECOVERY_CODES: usize = 10;
