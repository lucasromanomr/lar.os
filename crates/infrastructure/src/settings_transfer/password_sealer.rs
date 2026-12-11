//! Seals the settings file: Argon2id turns the password into a key, XChaCha20-Poly1305 encrypts.
//!
//! Layout: `MAGIC` (16 bytes) · salt (16) · nonce (24) · ciphertext with its tag. The magic is
//! also the associated data, so a file cannot be relabelled as another format version.

use argon2::Argon2;
use async_trait::async_trait;
use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{Key, XChaCha20Poly1305, XNonce};
use lar_domain::DomainError;
use lar_domain::settings_transfer::{SettingsSealer, TransferPassword};

const MAGIC: &[u8; 16] = b"LAROS-SETTINGS1\n";
const SALT: usize = 16;
const NONCE: usize = 24;

/// Password-based encryption of the settings file.
#[derive(Debug, Clone, Copy, Default)]
pub struct PasswordSealer;

fn not_a_file() -> DomainError {
    DomainError::invalid("settings_transfer_not_a_file", "not a LarOS settings file")
}

/// Argon2id with the crate's defaults (19 MiB, 2 passes): about a second on a Raspberry Pi.
fn key(password: &str, salt: &[u8]) -> Result<Key, DomainError> {
    let mut key = [0u8; 32];
    Argon2::default()
        .hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| DomainError::external("argon2", e))?;
    Ok(Key::from(key))
}

fn seal(plain: &[u8], password: &str) -> Result<Vec<u8>, DomainError> {
    let mut salt = [0u8; SALT];
    let mut nonce = [0u8; NONCE];
    getrandom::fill(&mut salt).map_err(|e| DomainError::external("random", e))?;
    getrandom::fill(&mut nonce).map_err(|e| DomainError::external("random", e))?;
    let cipher = XChaCha20Poly1305::new(&key(password, &salt)?);
    let sealed = cipher
        .encrypt(
            &XNonce::from(nonce),
            Payload {
                msg: plain,
                aad: MAGIC,
            },
        )
        .map_err(|_| DomainError::external("encrypt", "the settings could not be encrypted"))?;
    Ok([MAGIC.as_slice(), &salt, &nonce, &sealed].concat())
}

fn open(file: &[u8], password: &str) -> Result<Vec<u8>, DomainError> {
    let rest = file.strip_prefix(MAGIC.as_slice()).ok_or_else(not_a_file)?;
    if rest.len() < SALT + NONCE + 16 {
        return Err(not_a_file());
    }
    let (salt, rest) = rest.split_at(SALT);
    let (nonce, sealed) = rest.split_at(NONCE);
    let nonce: [u8; NONCE] = nonce.try_into().map_err(|_| not_a_file())?;
    let cipher = XChaCha20Poly1305::new(&key(password, salt)?);
    // A wrong password and a damaged file look the same to the tag check.
    cipher
        .decrypt(
            &XNonce::from(nonce),
            Payload {
                msg: sealed,
                aad: MAGIC,
            },
        )
        .map_err(|_| {
            DomainError::invalid(
                "settings_transfer_wrong_password",
                "wrong password or damaged file",
            )
        })
}

#[async_trait]
impl SettingsSealer for PasswordSealer {
    async fn seal(&self, plain: Vec<u8>, password: &TransferPassword) -> Result<Vec<u8>, DomainError> {
        let password = password.expose().to_owned();
        tokio::task::spawn_blocking(move || seal(&plain, &password))
            .await
            .map_err(|e| DomainError::external("seal", e))?
    }

    async fn open(&self, sealed: Vec<u8>, password: &str) -> Result<Vec<u8>, DomainError> {
        let password = password.to_owned();
        tokio::task::spawn_blocking(move || open(&sealed, &password))
            .await
            .map_err(|e| DomainError::external("open", e))?
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    #[tokio::test]
    async fn round_trip_and_refusals() {
        let password = TransferPassword::parse("a good password").unwrap();
        let file = PasswordSealer
            .seal(b"settings".to_vec(), &password)
            .await
            .unwrap();
        assert!(file.starts_with(MAGIC));
        assert!(!file.windows(8).any(|w| w == b"settings"));
        assert_eq!(
            PasswordSealer
                .open(file.clone(), "a good password")
                .await
                .unwrap(),
            b"settings"
        );
        let wrong = PasswordSealer
            .open(file.clone(), "another one")
            .await
            .unwrap_err();
        assert_eq!(wrong.code(), Some("settings_transfer_wrong_password"));
        let mut damaged = file;
        let last = damaged.len() - 1;
        damaged[last] ^= 1;
        assert!(PasswordSealer.open(damaged, "a good password").await.is_err());
        let other = PasswordSealer
            .open(b"PK\x03\x04 zip".to_vec(), "x")
            .await
            .unwrap_err();
        assert_eq!(other.code(), Some("settings_transfer_not_a_file"));
    }
}
