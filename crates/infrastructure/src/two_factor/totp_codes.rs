//! TOTP keys and recovery codes from the OS random source, checked with `lar-totp`.

use std::fmt::Write as _;
use std::time::{SystemTime, UNIX_EPOCH};

use lar_domain::DomainError;
use lar_domain::two_factor::{OneTimeCodes, RECOVERY_CODES, TotpSecret};
use lar_totp::{Secret, otpauth_uri, verify};
use sha2::{Digest, Sha256};

/// Key length: 160 bits, what RFC 4226 recommends for HMAC-SHA1.
const SECRET_BYTES: usize = 20;
/// Recovery code letters: no 0/o, 1/l/i, so a code copied by hand still works.
const ALPHABET: &[u8] = b"abcdefghjkmnpqrstuvwxyz23456789";
/// Characters per recovery code (about 50 bits), shown as two groups of five.
const CODE_CHARS: usize = 10;

/// [`OneTimeCodes`] over RFC 6238 with one step of clock drift allowed either way.
#[derive(Debug, Clone)]
pub struct TotpCodes {
    issuer: String,
}

impl TotpCodes {
    /// `issuer` is the name the authenticator app lists the account under.
    pub fn new(issuer: impl Into<String>) -> Self {
        Self {
            issuer: issuer.into(),
        }
    }
}

fn random(bytes: &mut [u8]) -> Result<(), DomainError> {
    getrandom::fill(bytes).map_err(|e| DomainError::external("random source", e))
}

fn stored(e: lar_totp::SecretError) -> DomainError {
    DomainError::external("stored two-factor key", e)
}

impl OneTimeCodes for TotpCodes {
    fn new_secret(&self) -> Result<TotpSecret, DomainError> {
        let mut bytes = vec![0u8; SECRET_BYTES];
        random(&mut bytes)?;
        let secret = Secret::from_bytes(bytes).map_err(stored)?;
        Ok(TotpSecret::new(secret.to_base32()))
    }

    fn setup_uri(&self, secret: &TotpSecret, account: &str) -> Result<String, DomainError> {
        let secret = Secret::from_base32(secret.as_str()).map_err(stored)?;
        Ok(otpauth_uri(&secret, &self.issuer, account))
    }

    fn matching_step(
        &self,
        secret: &TotpSecret,
        code: &str,
        now: SystemTime,
    ) -> Result<Option<u64>, DomainError> {
        let secret = Secret::from_base32(secret.as_str()).map_err(stored)?;
        let unix = now.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        Ok(verify(&secret, code, unix, 1))
    }

    fn new_recovery_codes(&self) -> Result<Vec<String>, DomainError> {
        let mut bytes = vec![0u8; RECOVERY_CODES * CODE_CHARS];
        random(&mut bytes)?;
        Ok(bytes
            .chunks(CODE_CHARS)
            .map(|chunk| {
                // shortcut: modulo bias over 31 letters is under 1%, irrelevant at 50 bits.
                let text: String = chunk
                    .iter()
                    .map(|b| char::from(ALPHABET[usize::from(*b) % ALPHABET.len()]))
                    .collect();
                format!("{}-{}", &text[..5], &text[5..])
            })
            .collect())
    }

    fn recovery_hash(&self, code: &str) -> String {
        let normal: String = code
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .map(|c| c.to_ascii_lowercase())
            .collect();
        Sha256::digest(normal.as_bytes())
            .iter()
            .fold(String::new(), |mut hex, b| {
                let _ = write!(hex, "{b:02x}");
                hex
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_key_verifies_its_own_code() {
        let codes = TotpCodes::new("LarOS");
        let secret = codes.new_secret().unwrap();
        assert_eq!(secret.as_str().len(), 32);
        let now = SystemTime::now();
        let unix = now.duration_since(UNIX_EPOCH).unwrap().as_secs();
        let key = Secret::from_base32(secret.as_str()).unwrap();
        let code = lar_totp::code_at(&key, lar_totp::step_at(unix));
        assert!(codes.matching_step(&secret, &code, now).unwrap().is_some());
        assert!(
            codes
                .setup_uri(&secret, "lucas")
                .unwrap()
                .starts_with("otpauth://totp/LarOS:lucas?")
        );
    }

    #[test]
    fn recovery_codes_are_distinct_and_forgiving() {
        let codes = TotpCodes::new("LarOS");
        let list = codes.new_recovery_codes().unwrap();
        assert_eq!(list.len(), RECOVERY_CODES);
        assert!(list.iter().all(|c| c.len() == 11 && c.as_bytes()[5] == b'-'));
        let first = &list[0];
        let messy = format!(" {} ", first.to_uppercase().replace('-', " "));
        assert_eq!(codes.recovery_hash(first), codes.recovery_hash(&messy));
        assert_ne!(codes.recovery_hash(first), codes.recovery_hash(&list[1]));
    }
}
