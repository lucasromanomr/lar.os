//! the previous installation keeps `salt:hash`: scrypt with Node's defaults (N=2^14, r=8, p=1),
//! a 64-byte key, and the hex salt used as text rather than decoded.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD_NO_PAD;

const KEY_HEX_LEN: usize = 128;

/// The same hash as a PHC string that LarOS's password check accepts, or `None` if it is not in that shape.
pub fn to_phc(stored: &str) -> Option<String> {
    let (salt, key_hex) = stored.split_once(':')?;
    if salt.is_empty() || salt.len() > 48 || key_hex.len() != KEY_HEX_LEN {
        return None;
    }
    let key = decode_hex(key_hex)?;
    Some(format!(
        "$scrypt$ln=14,r=8,p=1${}${}",
        STANDARD_NO_PAD.encode(salt.as_bytes()),
        STANDARD_NO_PAD.encode(key)
    ))
}

fn decode_hex(text: &str) -> Option<Vec<u8>> {
    text.as_bytes()
        .chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).ok()?, 16).ok())
        .collect()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use lar_domain::auth::PasswordHasher as _;

    use super::*;
    use crate::auth::Argon2PasswordHasher;

    fn homeio_hash(password: &str, salt: &str) -> String {
        let mut key = [0u8; 64];
        let params = scrypt::Params::new(14, 8, 1).unwrap();
        scrypt::scrypt(password.as_bytes(), salt.as_bytes(), &params, &mut key).unwrap();
        let hex: String = key.iter().map(|b| format!("{b:02x}")).collect();
        format!("{salt}:{hex}")
    }

    #[tokio::test]
    async fn imported_hash_keeps_the_old_password() {
        let stored = homeio_hash("my-password", "9f86d081884c7d659a2feaa0c55ad015");
        let phc = to_phc(&stored).unwrap();
        assert!(phc.starts_with("$scrypt$ln=14,r=8,p=1$"));
        let hasher = Argon2PasswordHasher;
        assert!(hasher.verify("my-password", Some(&phc)).await.unwrap());
        assert!(!hasher.verify("other", Some(&phc)).await.unwrap());
    }

    #[test]
    fn rejects_other_shapes() {
        for bad in [
            "",
            "nocolon",
            "salt:abc",
            ":".repeat(2).as_str(),
            &format!("s:{}", "zz".repeat(64)),
        ] {
            assert_eq!(to_phc(bad), None, "{bad}");
        }
    }
}
