//! `clientDataJSON`: what the browser says it signed.

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use serde::Deserialize;

use crate::{Error, RelyingParty};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ClientData {
    #[serde(rename = "type")]
    kind: String,
    challenge: String,
    origin: String,
    #[serde(default)]
    cross_origin: bool,
}

/// Checks the ceremony type, the challenge and the origin.
pub fn check(json: &[u8], kind: &str, challenge: &[u8], rp: &RelyingParty) -> Result<(), Error> {
    let data: ClientData = serde_json::from_slice(json).map_err(|_| Error::ClientData)?;
    if data.kind != kind {
        return Err(Error::ClientData);
    }
    let sent = URL_SAFE_NO_PAD
        .decode(data.challenge.trim_end_matches('='))
        .map_err(|_| Error::ClientData)?;
    if sent != challenge {
        return Err(Error::Challenge);
    }
    if data.origin != rp.origin || data.cross_origin {
        return Err(Error::Origin);
    }
    Ok(())
}
