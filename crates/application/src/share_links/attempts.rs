//! Failed-password budget per link and client network.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::ClientNetwork;
use lar_domain::share_links::ShareLinkId;

/// Wrong passwords allowed per link and network inside [`WINDOW`].
pub(super) const MAX_FAILURES: usize = 5;
/// How long a failed attempt is remembered.
pub(super) const WINDOW: Duration = Duration::from_secs(15 * 60);

type Key = (ShareLinkId, ClientNetwork);

// shortcut: in memory and per process, so a restart forgets failures (same as sign-in).
/// Attempts counted before checking, so parallel guesses cannot slip past.
#[derive(Debug, Clone, Default)]
pub(super) struct Attempts(Arc<Mutex<HashMap<Key, Vec<SystemTime>>>>);

impl Attempts {
    /// Records an attempt, or refuses when `key` already failed too often.
    pub(super) fn begin(&self, key: Key, now: SystemTime) -> Result<(), DomainError> {
        let mut map = self.lock();
        // A clock that went backwards counts the attempt as recent.
        let recent = |t: &SystemTime| now.duration_since(*t).unwrap_or_default() < WINDOW;
        map.retain(|_, times| {
            times.retain(recent);
            !times.is_empty()
        });
        let times = map.entry(key).or_default();
        if times.len() >= MAX_FAILURES {
            return Err(DomainError::RateLimited);
        }
        times.push(now);
        Ok(())
    }

    /// Forgets the attempts of `key` after a success.
    pub(super) fn clear(&self, key: Key) {
        self.lock().remove(&key);
    }

    fn lock(&self) -> MutexGuard<'_, HashMap<Key, Vec<SystemTime>>> {
        // Every update is a single step, so a poisoned map is still consistent.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
