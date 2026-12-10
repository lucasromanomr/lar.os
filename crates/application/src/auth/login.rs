use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::{Clock, PasswordHasher, SessionStore, TokenSource, UserRepository, Username};

use super::{SignedIn, start_session};

/// Failed sign-ins allowed per client address inside [`WINDOW`].
const MAX_FAILURES: usize = 5;
const WINDOW: Duration = Duration::from_secs(15 * 60);

/// Use case: sign in with username and password, limited per client address.
#[derive(Clone)]
pub struct Login {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
    // shortcut: in-memory and per process, so a restart forgets failures; persist if that matters.
    attempts: Arc<Mutex<HashMap<IpAddr, Vec<SystemTime>>>>,
}

impl std::fmt::Debug for Login {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Login").finish_non_exhaustive()
    }
}

impl Login {
    pub fn new(
        users: Arc<dyn UserRepository>,
        hasher: Arc<dyn PasswordHasher>,
        sessions: Arc<dyn SessionStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            users,
            hasher,
            sessions,
            clock,
            tokens,
            attempts: Arc::default(),
        }
    }

    /// Unknown user and wrong password give the same `Unauthorized`.
    pub async fn execute(
        &self,
        username: &str,
        password: &str,
        client: IpAddr,
    ) -> Result<SignedIn, DomainError> {
        // Counted before checking, so parallel guesses cannot slip past the limit.
        self.begin_attempt(client)?;
        let credentials = match Username::parse(username) {
            Ok(name) => self.users.find_credentials(&name).await?,
            Err(_) => None,
        };
        let hash = credentials.as_ref().map(|c| c.password_hash.as_str());
        if !self.hasher.verify(password, hash).await? {
            return Err(DomainError::Unauthorized);
        }
        let Some(credentials) = credentials else {
            return Err(DomainError::Unauthorized);
        };
        self.attempts().remove(&client);
        start_session(&*self.sessions, &*self.clock, &*self.tokens, credentials.user).await
    }

    /// Records an attempt from `client`, or refuses if it already failed too often.
    fn begin_attempt(&self, client: IpAddr) -> Result<(), DomainError> {
        let now = self.clock.now();
        let mut attempts = self.attempts();
        // A clock that went backwards counts the attempt as recent.
        let recent = |t: &SystemTime| now.duration_since(*t).unwrap_or_default() < WINDOW;
        attempts.retain(|_, times| {
            times.retain(recent);
            !times.is_empty()
        });
        let times = attempts.entry(client).or_default();
        if times.len() >= MAX_FAILURES {
            return Err(DomainError::RateLimited);
        }
        times.push(now);
        Ok(())
    }

    fn attempts(&self) -> std::sync::MutexGuard<'_, HashMap<IpAddr, Vec<SystemTime>>> {
        // The map stays consistent even if a holder panicked: every update is a single step.
        self.attempts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;

    use super::*;
    use crate::auth::fakes::Fakes;

    const HOME: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 0, 10));
    const OTHER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 0, 11));

    #[tokio::test]
    async fn right_password_signs_in() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let signed_in = f.login().execute("LUCAS", "secret-pass", HOME).await.unwrap();
        assert_eq!(signed_in.user.username.as_str(), "lucas");
        assert!(f.authenticate().execute(&signed_in.token).await.is_ok());
    }

    #[tokio::test]
    async fn wrong_password_and_unknown_user_look_the_same() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let login = f.login();
        let wrong = login.execute("lucas", "nope-nope", HOME).await.unwrap_err();
        let unknown = login.execute("ghost", "secret-pass", HOME).await.unwrap_err();
        let invalid = login.execute("!", "secret-pass", HOME).await.unwrap_err();
        for err in [wrong, unknown, invalid] {
            assert!(matches!(err, DomainError::Unauthorized));
        }
    }

    #[tokio::test]
    async fn five_failures_lock_the_client_out() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let login = f.login();
        for _ in 0..MAX_FAILURES {
            let err = login.execute("lucas", "wrong-pass", HOME).await.unwrap_err();
            assert!(matches!(err, DomainError::Unauthorized));
        }
        // Even the right password is refused while locked out.
        let err = login.execute("lucas", "secret-pass", HOME).await.unwrap_err();
        assert!(matches!(err, DomainError::RateLimited));
        // Another client is not affected.
        assert!(login.execute("lucas", "secret-pass", OTHER).await.is_ok());
        // The window passes and the client may try again.
        f.clock.advance(WINDOW);
        assert!(login.execute("lucas", "secret-pass", HOME).await.is_ok());
    }

    #[tokio::test]
    async fn success_resets_the_count() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let login = f.login();
        for _ in 0..MAX_FAILURES - 1 {
            let _ = login.execute("lucas", "wrong-pass", HOME).await;
        }
        login.execute("lucas", "secret-pass", HOME).await.unwrap();
        for _ in 0..MAX_FAILURES - 1 {
            let _ = login.execute("lucas", "wrong-pass", HOME).await;
        }
        assert!(login.execute("lucas", "secret-pass", HOME).await.is_ok());
    }
}
