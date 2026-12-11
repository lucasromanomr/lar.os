//! `authenticatorData`: the relying party hash, flags, counter and, at registration, the key.

use ring::digest::{SHA256, digest};

use crate::cbor;
use crate::{Error, RelyingParty};

const USER_PRESENT: u8 = 0x01;
const USER_VERIFIED: u8 = 0x04;
const BACKED_UP: u8 = 0x10;
const ATTESTED: u8 = 0x40;

/// The parts LarOS uses.
#[derive(Debug)]
pub struct AuthData {
    /// Signature counter; 0 when the authenticator does not count (synced passkeys).
    pub sign_count: u32,
    /// The passkey is synced to the user's other devices.
    pub backed_up: bool,
    /// At registration: the credential id and its COSE public key, as sent.
    pub credential: Option<(Vec<u8>, Vec<u8>)>,
}

/// Parses and checks the RP ID hash and that the user was present and verified.
pub fn parse(bytes: &[u8], rp: &RelyingParty) -> Result<AuthData, Error> {
    if bytes.len() < 37 {
        return Err(Error::AuthData);
    }
    if bytes[..32] != *digest(&SHA256, rp.id.as_bytes()).as_ref() {
        return Err(Error::RpId);
    }
    let flags = bytes[32];
    if flags & USER_PRESENT == 0 || flags & USER_VERIFIED == 0 {
        return Err(Error::UserNotVerified);
    }
    let sign_count = u32::from_be_bytes([bytes[33], bytes[34], bytes[35], bytes[36]]);
    let credential = if flags & ATTESTED != 0 {
        Some(attested(&bytes[37..])?)
    } else {
        None
    };
    Ok(AuthData {
        sign_count,
        backed_up: flags & BACKED_UP != 0,
        credential,
    })
}

/// aaguid (16) | id length (2) | id | COSE key.
fn attested(rest: &[u8]) -> Result<(Vec<u8>, Vec<u8>), Error> {
    if rest.len() < 18 {
        return Err(Error::AuthData);
    }
    let len = usize::from(u16::from_be_bytes([rest[16], rest[17]]));
    let id = rest.get(18..18 + len).ok_or(Error::AuthData)?.to_vec();
    if id.is_empty() || id.len() > 1023 {
        return Err(Error::AuthData);
    }
    let key = &rest[18 + len..];
    let (_, used) = cbor::decode(key)?;
    Ok((id, key[..used].to_vec()))
}
