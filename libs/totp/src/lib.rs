//! Time-based one-time passwords (RFC 6238): HMAC-SHA1, 6 digits, 30-second steps.
//!
//! Pure functions only: the caller supplies random bytes for a new secret and the current
//! time, and stores the last accepted step to refuse replays.
#![warn(missing_docs)]

mod secret;
mod uri;

use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use subtle::ConstantTimeEq;

pub use secret::{Secret, SecretError};
pub use uri::otpauth_uri;

/// Seconds in one time step.
pub const STEP_SECONDS: u64 = 30;
/// Digits in a code.
pub const DIGITS: u32 = 6;

/// The time step that contains `unix_seconds`.
#[must_use]
pub fn step_at(unix_seconds: u64) -> u64 {
    unix_seconds / STEP_SECONDS
}

/// The 6-digit code for `step`, zero-padded.
#[must_use]
pub fn code_at(secret: &Secret, step: u64) -> String {
    let value = truncate(secret, step) % 10u32.pow(DIGITS);
    format!("{value:0width$}", width = DIGITS as usize)
}

/// The step `code` belongs to, looking `skew` steps either side of `unix_seconds`, or `None`.
///
/// Spaces in `code` are ignored so "123 456" works; anything else that is not 6 digits fails.
#[must_use]
pub fn verify(secret: &Secret, code: &str, unix_seconds: u64, skew: u64) -> Option<u64> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    if code.len() != DIGITS as usize || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let now = step_at(unix_seconds);
    let first = now.saturating_sub(skew);
    // Check every candidate so the time taken does not say which one matched.
    let mut found = None;
    for step in first..=now.saturating_add(skew) {
        if bool::from(code_at(secret, step).as_bytes().ct_eq(code.as_bytes())) {
            found = Some(step);
        }
    }
    found
}

/// Dynamic truncation of HMAC-SHA1(secret, step) to a 31-bit number (RFC 4226 §5.3).
fn truncate(secret: &Secret, step: u64) -> u32 {
    // shortcut: HMAC accepts keys of any length, so this never fails.
    let Ok(mut mac) = Hmac::<Sha1>::new_from_slice(secret.bytes()) else {
        return 0;
    };
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();
    let offset = usize::from(digest[digest.len() - 1] & 0x0f);
    let bytes = [
        digest[offset],
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ];
    u32::from_be_bytes(bytes) & 0x7fff_ffff
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rfc_secret() -> Secret {
        Secret::from_bytes(b"12345678901234567890".to_vec()).unwrap()
    }

    #[test]
    fn matches_the_rfc_6238_vectors() {
        // RFC 6238 appendix B lists 8-digit SHA-1 codes; the last 6 digits are ours.
        let cases = [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_111_111_111, "050471"),
            (1_234_567_890, "005924"),
            (2_000_000_000, "279037"),
            (20_000_000_000, "353130"),
        ];
        for (time, code) in cases {
            assert_eq!(code_at(&rfc_secret(), step_at(time)), code, "t={time}");
        }
    }

    #[test]
    fn verify_accepts_neighbouring_steps_only() {
        let secret = rfc_secret();
        let now = 1_111_111_111;
        let previous = code_at(&secret, step_at(now) - 1);
        assert_eq!(verify(&secret, &previous, now, 1), Some(step_at(now) - 1));
        assert_eq!(verify(&secret, &previous, now, 0), None);
        let old = code_at(&secret, step_at(now) - 2);
        assert_eq!(verify(&secret, &old, now, 1), None);
    }

    #[test]
    fn verify_ignores_spaces_and_rejects_junk() {
        let secret = rfc_secret();
        assert_eq!(verify(&secret, "050 471", 1_111_111_111, 0), Some(37_037_037));
        for junk in ["", "05047", "0504711", "abcdef", "05047a"] {
            assert_eq!(verify(&secret, junk, 1_111_111_111, 1), None, "{junk}");
        }
    }
}
