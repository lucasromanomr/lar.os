//! Port: the WebAuthn cryptography.

use super::RelyingParty;
use crate::DomainError;

/// A credential the authenticator proved at registration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifiedCredential {
    pub credential_id: Vec<u8>,
    pub public_key: Vec<u8>,
    pub sign_count: u32,
    pub backed_up: bool,
}

/// Checks what the browser answered. Failures are `passkeys_rejected` rules: the user sees
/// "the passkey was not accepted", the log gets the reason.
pub trait PasskeyVerifier: Send + Sync {
    /// Checks `navigator.credentials.create()` output.
    fn registration(
        &self,
        rp: &RelyingParty,
        challenge: &[u8],
        client_data_json: &[u8],
        attestation_object: &[u8],
    ) -> Result<VerifiedCredential, DomainError>;

    /// Checks `navigator.credentials.get()` output; answers the counter to store.
    #[allow(clippy::too_many_arguments)]
    fn assertion(
        &self,
        rp: &RelyingParty,
        challenge: &[u8],
        client_data_json: &[u8],
        authenticator_data: &[u8],
        signature: &[u8],
        public_key: &[u8],
        stored_count: u32,
    ) -> Result<u32, DomainError>;
}
