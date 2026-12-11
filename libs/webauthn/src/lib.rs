//! WebAuthn (passkey) verification for a server: checks a registration and a sign-in
//! assertion against the challenge it issued and the name the user reached it by.
//!
//! Scope: attestation `none` only (the browser strips attestation when asked for `none`,
//! which is what passkeys use), user verification required, algorithms ES256, EdDSA and
//! RS256. No I/O: the caller stores challenges, credentials and counters.
#![warn(missing_docs)]

mod auth_data;
pub mod cbor;
mod client_data;
mod cose;

use ring::digest::{SHA256, digest};

pub use cose::ALGORITHMS;

/// Why a ceremony was refused. The text is for logs only.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    /// Malformed CBOR.
    #[error("malformed CBOR")]
    Cbor,
    /// `clientDataJSON` is malformed or of the wrong ceremony type.
    #[error("bad client data")]
    ClientData,
    /// The challenge is not the one issued.
    #[error("challenge mismatch")]
    Challenge,
    /// The page origin is not this server's.
    #[error("origin mismatch")]
    Origin,
    /// `authenticatorData` is malformed or lacks the credential at registration.
    #[error("bad authenticator data")]
    AuthData,
    /// The credential belongs to another name (relying party).
    #[error("relying party mismatch")]
    RpId,
    /// The user was not present or not verified (PIN, Face ID, fingerprint).
    #[error("user not verified")]
    UserNotVerified,
    /// The attestation is not `none`.
    #[error("unsupported attestation")]
    Attestation,
    /// The key algorithm is not ES256, EdDSA or RS256.
    #[error("unsupported algorithm")]
    Algorithm,
    /// The public key is malformed.
    #[error("bad public key")]
    Key,
    /// The signature does not verify.
    #[error("bad signature")]
    Signature,
    /// The signature counter went backwards: the authenticator may have been cloned.
    #[error("signature counter went backwards")]
    Counter,
}

/// Who the passkeys belong to: the host name the user reached the server by, and the page
/// origin (`https://<id>[:port]`, or `http://localhost:<port>`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelyingParty {
    /// Relying party ID, a host name without port.
    pub id: String,
    /// Exact origin the browser reports.
    pub origin: String,
}

/// A credential accepted at registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewCredential {
    /// Credential id chosen by the authenticator.
    pub id: Vec<u8>,
    /// COSE public key, kept as sent for later checks.
    pub public_key: Vec<u8>,
    /// Signature counter at registration.
    pub sign_count: u32,
    /// Synced to the user's other devices (iCloud Keychain, Google Password Manager...).
    pub backed_up: bool,
}

/// Checks `navigator.credentials.create()` output.
///
/// # Errors
/// Any [`Error`] when the response does not match the challenge, origin or relying party.
pub fn verify_registration(
    rp: &RelyingParty,
    challenge: &[u8],
    client_data_json: &[u8],
    attestation_object: &[u8],
) -> Result<NewCredential, Error> {
    client_data::check(client_data_json, "webauthn.create", challenge, rp)?;
    let (attestation, _) = cbor::decode(attestation_object)?;
    if attestation.text_key("fmt") != Some(&cbor::Value::Text("none".into())) {
        return Err(Error::Attestation);
    }
    let auth = attestation
        .text_key("authData")
        .and_then(cbor::Value::as_bytes)
        .ok_or(Error::AuthData)?;
    let parsed = auth_data::parse(auth, rp)?;
    let (id, public_key) = parsed.credential.ok_or(Error::AuthData)?;
    cose::check_key(&cbor::decode(&public_key)?.0)?;
    Ok(NewCredential {
        id,
        public_key,
        sign_count: parsed.sign_count,
        backed_up: parsed.backed_up,
    })
}

/// Checks `navigator.credentials.get()` output against the stored key; returns the new
/// signature counter to store.
///
/// # Errors
/// Any [`Error`]; [`Error::Counter`] when a counting authenticator went backwards.
pub fn verify_assertion(
    rp: &RelyingParty,
    challenge: &[u8],
    client_data_json: &[u8],
    authenticator_data: &[u8],
    signature: &[u8],
    public_key: &[u8],
    stored_count: u32,
) -> Result<u32, Error> {
    client_data::check(client_data_json, "webauthn.get", challenge, rp)?;
    let parsed = auth_data::parse(authenticator_data, rp)?;
    let (key, _) = cbor::decode(public_key)?;
    let message = [authenticator_data, digest(&SHA256, client_data_json).as_ref()].concat();
    cose::verify(&key, &message, signature)?;
    if (parsed.sign_count != 0 || stored_count != 0) && parsed.sign_count <= stored_count {
        return Err(Error::Counter);
    }
    Ok(parsed.sign_count)
}

#[cfg(test)]
mod tests;
