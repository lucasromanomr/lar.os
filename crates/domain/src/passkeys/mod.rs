//! Passkeys (WebAuthn): sign-in with a key kept by the phone, computer or password manager,
//! unlocked with Face ID, a fingerprint or the device PIN. A passkey belongs to one host
//! name (the relying party), so the same server reached by another name needs its own.

mod passkey;
mod passkey_store;
mod passkey_verifier;
mod relying_party;

pub use passkey::{NewPasskey, Passkey};
pub use passkey_store::PasskeyStore;
pub use passkey_verifier::{PasskeyVerifier, VerifiedCredential};
pub use relying_party::RelyingParty;

/// COSE algorithms offered to browsers, best first: ES256, EdDSA, RS256 (Windows Hello).
pub const ALGORITHMS: [i64; 3] = [-7, -8, -257];
