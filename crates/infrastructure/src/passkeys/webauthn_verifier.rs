//! [`PasskeyVerifier`] over `lar-webauthn`.

use lar_domain::DomainError;
use lar_domain::passkeys::{PasskeyVerifier, RelyingParty, VerifiedCredential};
use lar_webauthn as webauthn;

/// Checks registrations and assertions; any failure is the `passkeys_rejected` rule, with the
/// reason in the log only.
#[derive(Debug, Default, Clone, Copy)]
pub struct WebauthnVerifier;

fn party(rp: &RelyingParty) -> webauthn::RelyingParty {
    webauthn::RelyingParty {
        id: rp.id.clone(),
        origin: rp.origin.clone(),
    }
}

fn rejected(e: webauthn::Error) -> DomainError {
    tracing::info!(reason = %e, "passkey refused");
    DomainError::invalid("passkeys_rejected", "the passkey was not accepted")
}

impl PasskeyVerifier for WebauthnVerifier {
    fn registration(
        &self,
        rp: &RelyingParty,
        challenge: &[u8],
        client_data_json: &[u8],
        attestation_object: &[u8],
    ) -> Result<VerifiedCredential, DomainError> {
        let made = webauthn::verify_registration(&party(rp), challenge, client_data_json, attestation_object)
            .map_err(rejected)?;
        Ok(VerifiedCredential {
            credential_id: made.id,
            public_key: made.public_key,
            sign_count: made.sign_count,
            backed_up: made.backed_up,
        })
    }

    fn assertion(
        &self,
        rp: &RelyingParty,
        challenge: &[u8],
        client_data_json: &[u8],
        authenticator_data: &[u8],
        signature: &[u8],
        public_key: &[u8],
        stored_count: u32,
    ) -> Result<u32, DomainError> {
        webauthn::verify_assertion(
            &party(rp),
            challenge,
            client_data_json,
            authenticator_data,
            signature,
            public_key,
            stored_count,
        )
        .map_err(rejected)
    }
}
