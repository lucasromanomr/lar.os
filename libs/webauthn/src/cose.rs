//! COSE public keys (RFC 9053) and signature checks for the algorithms passkeys use.

use ring::signature::{self, RsaPublicKeyComponents, UnparsedPublicKey};

use crate::Error;
use crate::cbor::Value;

const ES256: i128 = -7;
const EDDSA: i128 = -8;
const RS256: i128 = -257;

/// Algorithms offered to the browser, in order of preference.
pub const ALGORITHMS: [i64; 3] = [-7, -8, -257];

/// Checks the key is one we can verify; called at registration so a bad key never gets stored.
pub fn check_key(key: &Value) -> Result<(), Error> {
    match algorithm(key)? {
        ES256 => ec2(key).map(|_| ()),
        EDDSA => okp(key).map(|_| ()),
        _ => rsa(key).map(|_| ()),
    }
}

/// Verifies `signature` over `message` with the COSE `key`.
pub fn verify(key: &Value, message: &[u8], signature_bytes: &[u8]) -> Result<(), Error> {
    let ok = match algorithm(key)? {
        ES256 => UnparsedPublicKey::new(&signature::ECDSA_P256_SHA256_ASN1, ec2(key)?)
            .verify(message, signature_bytes),
        EDDSA => UnparsedPublicKey::new(&signature::ED25519, okp(key)?).verify(message, signature_bytes),
        _ => {
            let (n, e) = rsa(key)?;
            RsaPublicKeyComponents { n, e }.verify(
                &signature::RSA_PKCS1_2048_8192_SHA256,
                message,
                signature_bytes,
            )
        }
    };
    ok.map_err(|_| Error::Signature)
}

fn algorithm(key: &Value) -> Result<i128, Error> {
    match key.int_key(3).and_then(Value::as_int) {
        Some(alg @ (ES256 | EDDSA | RS256)) => Ok(alg),
        _ => Err(Error::Algorithm),
    }
}

fn bytes(key: &Value, label: i128) -> Result<&[u8], Error> {
    key.int_key(label).and_then(Value::as_bytes).ok_or(Error::Key)
}

/// P-256 point as `04 | x | y`.
fn ec2(key: &Value) -> Result<Vec<u8>, Error> {
    let (kty, crv) = (
        key.int_key(1).and_then(Value::as_int),
        key.int_key(-1).and_then(Value::as_int),
    );
    let (x, y) = (bytes(key, -2)?, bytes(key, -3)?);
    if kty != Some(2) || crv != Some(1) || x.len() != 32 || y.len() != 32 {
        return Err(Error::Key);
    }
    Ok([&[0x04][..], x, y].concat())
}

/// Ed25519 public key.
fn okp(key: &Value) -> Result<Vec<u8>, Error> {
    let (kty, crv) = (
        key.int_key(1).and_then(Value::as_int),
        key.int_key(-1).and_then(Value::as_int),
    );
    let x = bytes(key, -2)?;
    if kty != Some(1) || crv != Some(6) || x.len() != 32 {
        return Err(Error::Key);
    }
    Ok(x.to_vec())
}

/// RSA modulus and exponent.
fn rsa(key: &Value) -> Result<(&[u8], &[u8]), Error> {
    if key.int_key(1).and_then(Value::as_int) != Some(3) {
        return Err(Error::Key);
    }
    Ok((bytes(key, -1)?, bytes(key, -2)?))
}
