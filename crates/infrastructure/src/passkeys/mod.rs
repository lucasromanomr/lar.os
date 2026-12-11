//! Adapters of passkeys: the WebAuthn checks (`lar-webauthn`) and the SQLite rows.

mod sqlite_passkey_store;
mod webauthn_verifier;

pub use sqlite_passkey_store::SqlitePasskeyStore;
pub use webauthn_verifier::WebauthnVerifier;
