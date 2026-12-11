//! Sign-ins waiting for their second step.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::auth::User;

/// How long the code may take after the password.
pub(super) const TTL: Duration = Duration::from_secs(5 * 60);
/// Wrong codes allowed per challenge; then the password has to be typed again.
pub(super) const MAX_TRIES: u8 = 5;

#[derive(Debug)]
struct Pending {
    user: User,
    expires: SystemTime,
    tries: u8,
}

/// Challenges handed out after a right password, kept in memory: a restart only means
/// typing the password again.
#[derive(Debug, Clone, Default)]
pub struct PendingSignIns(Arc<Mutex<HashMap<String, Pending>>>);

impl PendingSignIns {
    /// Remembers `challenge` for `user` until [`TTL`] after `now`.
    pub(super) fn insert(&self, challenge: String, user: User, now: SystemTime) {
        let mut map = self.map();
        map.retain(|_, p| p.expires > now);
        map.insert(
            challenge,
            Pending {
                user,
                expires: now + TTL,
                tries: 0,
            },
        );
    }

    /// Counts one attempt and returns the user, or `None` when the challenge is unknown,
    /// expired or out of tries (it is then forgotten).
    pub(super) fn attempt(&self, challenge: &str, now: SystemTime) -> Option<User> {
        let mut map = self.map();
        let pending = map.get_mut(challenge)?;
        if pending.expires <= now || pending.tries >= MAX_TRIES {
            map.remove(challenge);
            return None;
        }
        pending.tries += 1;
        Some(pending.user.clone())
    }

    /// Forgets a challenge once it has been used.
    pub(super) fn finish(&self, challenge: &str) {
        self.map().remove(challenge);
    }

    fn map(&self) -> MutexGuard<'_, HashMap<String, Pending>> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use lar_domain::auth::{Role, Username};

    use super::*;

    fn lucas() -> User {
        User {
            id: 1,
            username: Username::parse("lucas").unwrap(),
            role: Role::Admin,
        }
    }

    #[test]
    fn a_challenge_lasts_five_tries_and_five_minutes() {
        let pending = PendingSignIns::default();
        let now = SystemTime::UNIX_EPOCH;
        pending.insert("c".into(), lucas(), now);
        for _ in 0..MAX_TRIES {
            assert!(pending.attempt("c", now).is_some());
        }
        assert!(pending.attempt("c", now).is_none());
        pending.insert("d".into(), lucas(), now);
        assert!(pending.attempt("d", now + TTL).is_none());
        assert!(pending.attempt("unknown", now).is_none());
    }
}
