//! WireGuard keys from the operating system's random source.

use lar_domain::DomainError;
use lar_domain::wireguard::{KeyMaker, KeyPair, PublicKey, SecretKey};
use x25519_dalek::{PublicKey as Point, StaticSecret};

/// Curve25519 key pairs as `wg genkey | wg pubkey` makes them, without the tool.
#[derive(Debug, Clone, Copy, Default)]
pub struct X25519Keys;

fn random() -> Result<[u8; 32], DomainError> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|e| DomainError::external("random source", e))?;
    Ok(bytes)
}

impl KeyMaker for X25519Keys {
    fn pair(&self) -> Result<KeyPair, DomainError> {
        let secret = StaticSecret::from(random()?);
        let public = Point::from(&secret);
        Ok(KeyPair {
            // `to_bytes` is the clamped scalar, as `wg genkey` prints it.
            private: SecretKey::from_bytes(secret.to_bytes()),
            public: PublicKey::from_bytes(public.to_bytes()),
        })
    }

    fn preshared(&self) -> Result<SecretKey, DomainError> {
        Ok(SecretKey::from_bytes(random()?))
    }
}

#[cfg(test)]
mod tests {
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;

    use super::*;

    #[test]
    fn public_key_matches_wg_pubkey() {
        // Known pair: `echo <private> | wg pubkey`.
        let private = "yAnz5TF+lXXJte14tji3zlMNq+hd2rYUIgJBgB3fBmk=";
        let public = "HIgo9xNzJMWLKASShiTqIybxZ0U3wGLiUeJ1PKf8ykw=";
        let bytes: [u8; 32] = STANDARD.decode(private).unwrap().try_into().unwrap();
        let point = Point::from(&StaticSecret::from(bytes));
        assert_eq!(STANDARD.encode(point.to_bytes()), public);
    }

    #[test]
    fn makes_different_keys() {
        let a = X25519Keys.pair().unwrap();
        let b = X25519Keys.pair().unwrap();
        assert_ne!(a.public, b.public);
        assert_ne!(X25519Keys.preshared().unwrap(), X25519Keys.preshared().unwrap());
    }
}
