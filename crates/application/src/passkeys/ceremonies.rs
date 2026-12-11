//! Challenges handed to the browser, waiting for its answer.

use std::collections::HashMap;
use std::fmt::Write as _;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::TokenSource;
use lar_domain::passkeys::RelyingParty;

/// How long the browser may take (the passkey sheet, Face ID, picking a device).
const TTL: Duration = Duration::from_secs(5 * 60);

/// One pending ceremony: its challenge, the name it was asked on and, for registration, who.
#[derive(Debug, Clone)]
pub(super) struct Ceremony {
    pub challenge: Vec<u8>,
    pub rp: RelyingParty,
    pub user_id: Option<i64>,
    expires: SystemTime,
}

/// Pending ceremonies in memory, keyed by the hex of their challenge; each is used once.
#[derive(Debug, Clone, Default)]
pub struct Ceremonies(Arc<Mutex<HashMap<String, Ceremony>>>);

impl Ceremonies {
    /// Starts one; answers its key and challenge.
    pub(super) fn start(
        &self,
        tokens: &dyn TokenSource,
        rp: RelyingParty,
        user_id: Option<i64>,
        now: SystemTime,
    ) -> Result<(String, Vec<u8>), DomainError> {
        let challenge = tokens.new_token()?.as_bytes().to_vec();
        let key = challenge.iter().fold(String::new(), |mut hex, b| {
            let _ = write!(hex, "{b:02x}");
            hex
        });
        let mut map = self.map();
        map.retain(|_, c| c.expires > now);
        map.insert(
            key.clone(),
            Ceremony {
                challenge: challenge.clone(),
                rp,
                user_id,
                expires: now + TTL,
            },
        );
        Ok((key, challenge))
    }

    /// Takes the ceremony out, so it cannot be answered twice.
    pub(super) fn take(&self, key: &str, now: SystemTime) -> Result<Ceremony, DomainError> {
        self.map()
            .remove(key)
            .filter(|c| c.expires > now)
            .ok_or_else(|| DomainError::invalid("passkeys_expired", "the passkey request expired; try again"))
    }

    fn map(&self) -> MutexGuard<'_, HashMap<String, Ceremony>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
