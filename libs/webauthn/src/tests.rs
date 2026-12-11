//! End-to-end checks with keys made by `ring`, as an authenticator would.
#![allow(clippy::unwrap_used)]

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::rand::SystemRandom;
use ring::signature::{self, EcdsaKeyPair, Ed25519KeyPair, KeyPair};

use super::*;

fn rp() -> RelyingParty {
    RelyingParty {
        id: "lar.local".into(),
        origin: "https://lar.local".into(),
    }
}

fn client(kind: &str, challenge: &[u8], origin: &str) -> Vec<u8> {
    format!(
        r#"{{"type":"{kind}","challenge":"{}","origin":"{origin}","crossOrigin":false}}"#,
        URL_SAFE_NO_PAD.encode(challenge)
    )
    .into_bytes()
}

/// Minimal CBOR writer for the test fixtures.
fn head(major: u8, len: usize) -> Vec<u8> {
    let len = u64::try_from(len).unwrap();
    if len < 24 {
        vec![(major << 5) | u8::try_from(len).unwrap()]
    } else if len < 256 {
        vec![(major << 5) | 24, u8::try_from(len).unwrap()]
    } else {
        let mut v = vec![(major << 5) | 25];
        v.extend_from_slice(&u16::try_from(len).unwrap().to_be_bytes());
        v
    }
}
fn bstr(b: &[u8]) -> Vec<u8> {
    [head(2, b.len()), b.to_vec()].concat()
}
fn tstr(t: &str) -> Vec<u8> {
    [head(3, t.len()), t.as_bytes().to_vec()].concat()
}
fn int(i: i64) -> Vec<u8> {
    if i >= 0 {
        head(0, usize::try_from(i).unwrap())
    } else {
        head(1, usize::try_from(-1 - i).unwrap())
    }
}

fn es256_cose(public: &[u8]) -> Vec<u8> {
    [
        vec![0xa5],
        int(1),
        int(2),
        int(3),
        int(-7),
        int(-1),
        int(1),
        int(-2),
        bstr(&public[1..33]),
        int(-3),
        bstr(&public[33..65]),
    ]
    .concat()
}

fn ed25519_cose(public: &[u8]) -> Vec<u8> {
    [
        vec![0xa4],
        int(1),
        int(1),
        int(3),
        int(-8),
        int(-1),
        int(6),
        int(-2),
        bstr(public),
    ]
    .concat()
}

fn auth_data(rp_id: &str, flags: u8, count: u32, credential: Option<(&[u8], &[u8])>) -> Vec<u8> {
    let mut out = digest(&SHA256, rp_id.as_bytes()).as_ref().to_vec();
    out.push(flags);
    out.extend_from_slice(&count.to_be_bytes());
    if let Some((id, key)) = credential {
        out.extend_from_slice(&[0; 16]);
        out.extend_from_slice(&u16::try_from(id.len()).unwrap().to_be_bytes());
        out.extend_from_slice(id);
        out.extend_from_slice(key);
    }
    out
}

fn attestation(fmt: &str, auth: &[u8]) -> Vec<u8> {
    [
        vec![0xa3],
        tstr("fmt"),
        tstr(fmt),
        tstr("attStmt"),
        vec![0xa0],
        tstr("authData"),
        bstr(auth),
    ]
    .concat()
}

struct Es256(EcdsaKeyPair);

impl Es256 {
    fn new() -> Self {
        let rng = SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&signature::ECDSA_P256_SHA256_ASN1_SIGNING, &rng).unwrap();
        Self(
            EcdsaKeyPair::from_pkcs8(&signature::ECDSA_P256_SHA256_ASN1_SIGNING, pkcs8.as_ref(), &rng)
                .unwrap(),
        )
    }
    fn cose(&self) -> Vec<u8> {
        es256_cose(self.0.public_key().as_ref())
    }
    fn sign(&self, auth: &[u8], client: &[u8]) -> Vec<u8> {
        let message = [auth, digest(&SHA256, client).as_ref()].concat();
        self.0
            .sign(&SystemRandom::new(), &message)
            .unwrap()
            .as_ref()
            .to_vec()
    }
}

#[test]
fn registers_and_signs_in_with_es256() {
    let key = Es256::new();
    let challenge = b"registration-challenge";
    let auth = auth_data("lar.local", 0x45 | 0x10, 0, Some((b"cred-1", &key.cose())));
    let made = verify_registration(
        &rp(),
        challenge,
        &client("webauthn.create", challenge, "https://lar.local"),
        &attestation("none", &auth),
    )
    .unwrap();
    assert_eq!(made.id, b"cred-1");
    assert!(made.backed_up);

    let challenge = b"sign-in-challenge";
    let client_json = client("webauthn.get", challenge, "https://lar.local");
    let auth = auth_data("lar.local", 0x05, 0, None);
    let sig = key.sign(&auth, &client_json);
    assert_eq!(
        verify_assertion(&rp(), challenge, &client_json, &auth, &sig, &made.public_key, 0),
        Ok(0)
    );
    let mut bad = sig.clone();
    let last = bad.len() - 1;
    bad[last] ^= 1;
    assert_eq!(
        verify_assertion(&rp(), challenge, &client_json, &auth, &bad, &made.public_key, 0),
        Err(Error::Signature)
    );
}

#[test]
fn signs_in_with_ed25519_and_checks_the_counter() {
    let rng = SystemRandom::new();
    let pair = Ed25519KeyPair::from_pkcs8(Ed25519KeyPair::generate_pkcs8(&rng).unwrap().as_ref()).unwrap();
    let cose = ed25519_cose(pair.public_key().as_ref());
    let challenge = b"c";
    let client_json = client("webauthn.get", challenge, "https://lar.local");
    let auth = auth_data("lar.local", 0x05, 7, None);
    let message = [&auth[..], digest(&SHA256, &client_json).as_ref()].concat();
    let sig = pair.sign(&message);
    assert_eq!(
        verify_assertion(&rp(), challenge, &client_json, &auth, sig.as_ref(), &cose, 6),
        Ok(7)
    );
    assert_eq!(
        verify_assertion(&rp(), challenge, &client_json, &auth, sig.as_ref(), &cose, 7),
        Err(Error::Counter)
    );
}

#[test]
fn refuses_other_names_origins_challenges_and_unverified_users() {
    let key = Es256::new();
    let reg = |rp_id: &str, flags: u8, origin: &str, fmt: &str, challenge: &[u8]| {
        let auth = auth_data(rp_id, flags, 0, Some((b"id", &key.cose())));
        verify_registration(
            &rp(),
            b"right",
            &client("webauthn.create", challenge, origin),
            &attestation(fmt, &auth),
        )
    };
    assert_eq!(
        reg("evil.example", 0x45, "https://lar.local", "none", b"right"),
        Err(Error::RpId)
    );
    assert_eq!(
        reg("lar.local", 0x45, "https://evil.example", "none", b"right"),
        Err(Error::Origin)
    );
    assert_eq!(
        reg("lar.local", 0x45, "https://lar.local", "none", b"wrong"),
        Err(Error::Challenge)
    );
    assert_eq!(
        reg("lar.local", 0x41, "https://lar.local", "none", b"right"),
        Err(Error::UserNotVerified)
    );
    assert_eq!(
        reg("lar.local", 0x45, "https://lar.local", "packed", b"right"),
        Err(Error::Attestation)
    );
    let get = client("webauthn.get", b"right", "https://lar.local");
    let auth = attestation(
        "none",
        &auth_data("lar.local", 0x45, 0, Some((b"id", &key.cose()))),
    );
    assert_eq!(
        verify_registration(&rp(), b"right", &get, &auth),
        Err(Error::ClientData)
    );
}
