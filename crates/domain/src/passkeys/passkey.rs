//! A registered passkey.

use std::time::SystemTime;

/// A passkey as stored: its public half and where it works.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Passkey {
    /// Public handle for the list and deletion.
    pub id: i64,
    pub user_id: i64,
    /// Credential id chosen by the authenticator.
    pub credential_id: Vec<u8>,
    /// COSE public key.
    pub public_key: Vec<u8>,
    pub sign_count: u32,
    /// Host name it was made for.
    pub rp_id: String,
    /// Label shown in the list, from the browser that made it ("Safari on iPhone").
    pub name: String,
    /// Synced to the user's other devices.
    pub backed_up: bool,
    pub created_at: SystemTime,
    pub last_used_at: Option<SystemTime>,
}

/// What registration adds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewPasskey {
    pub user_id: i64,
    pub credential_id: Vec<u8>,
    pub public_key: Vec<u8>,
    pub sign_count: u32,
    pub rp_id: String,
    pub name: String,
    pub backed_up: bool,
}
