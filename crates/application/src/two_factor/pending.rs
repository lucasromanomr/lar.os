//! Sign-ins waiting for their second step.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::auth::User;

/// How long the code may take after the password.
pub(super) const TTL: Duration = Duration::from_secs(5 * 60);
/// Wrong codes allowed per challenge; then the password has to be typed again.
pub(super) const MAX_TRIES: u8 = 5;
/// Wrong codes allowed per user inside [`FAILURE_WINDOW`], across every challenge. A right
/// password hands out a fresh challenge each time, so without this cap someone who knows
/// the password could keep guessing codes (three of a million match at any moment).
pub(super) const MAX_USER_FAILURES: usize = 10;
pub(super) const FAILURE_WINDOW: Duration = Duration::from_secs(15 * 60);

#[derive(Debug)]
struct Pending {
    user: User,
    expires: SystemTime,
    tries: u8,
}

#[derive(Debug, Default)]
struct State {
    pending: HashMap<String, Pending>,
    /// Wrong codes per user id, newest last.
    failures: HashMap<i64, Vec<SystemTime>>,
}

/// Challenges handed out after a right password, kept in memory: a restart only means
/// typing the password again.
#[derive(Debug, Clone, Default)]
pub struct PendingSignIns(Arc<Mutex<State>>);

impl PendingSignIns {
    /// Remembers `challenge` for `user` until [`TTL`] after `now`.
    pub(super) fn insert(&self, challenge: String, user: User, now: SystemTime) {
        let mut state = self.state();
        state.pending.retain(|_, p| p.expires > now);
        state.pending.insert(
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
        let mut state = self.state();
        let pending = state.pending.get_mut(challenge)?;
        if pending.expires <= now || pending.tries >= MAX_TRIES {
            state.pending.remove(challenge);
            return None;
        }
        pending.tries += 1;
        Some(pending.user.clone())
    }

    /// Forgets a challenge once it has been used, and the user's wrong codes with it.
    pub(super) fn finish(&self, challenge: &str, user_id: i64) {
        let mut state = self.state();
        state.pending.remove(challenge);
        state.failures.remove(&user_id);
    }

    /// Records a wrong code for `user_id`.
    pub(super) fn record_failure(&self, user_id: i64, now: SystemTime) {
        self.state().failures.entry(user_id).or_default().push(now);
    }

    /// Whether `user_id` had [`MAX_USER_FAILURES`] wrong codes inside the window; then no
    /// code is checked until the window has passed.
    pub(super) fn locked(&self, user_id: i64, now: SystemTime) -> bool {
        let mut state = self.state();
        // A clock that went backwards counts the failure as recent.
        let recent = |t: &SystemTime| now.duration_since(*t).unwrap_or_default() < FAILURE_WINDOW;
        state.failures.retain(|_, times| {
            times.retain(recent);
            !times.is_empty()
        });
        state
            .failures
            .get(&user_id)
            .is_some_and(|t| t.len() >= MAX_USER_FAILURES)
    }

    fn state(&self) -> MutexGuard<'_, State> {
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

    #[test]
    fn wrong_codes_add_up_across_challenges_until_one_is_right() {
        let pending = PendingSignIns::default();
        let now = SystemTime::UNIX_EPOCH;
        for _ in 0..MAX_USER_FAILURES {
            assert!(!pending.locked(1, now));
            pending.record_failure(1, now);
        }
        assert!(pending.locked(1, now));
        assert!(!pending.locked(2, now));
        assert!(!pending.locked(1, now + FAILURE_WINDOW));
        pending.record_failure(1, now);
        pending.insert("c".into(), lucas(), now);
        pending.finish("c", 1);
        assert!(!pending.locked(1, now));
    }
}
