use std::collections::HashMap;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::{Clock, PasswordHasher, SessionStore, TokenSource, UserRepository, Username};
use lar_domain::notifications::{Category, Level, NewNotification, Notifier};

use super::{SignedIn, start_session};
use crate::two_factor::SecondFactorGate;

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
    second_factor: Option<SecondFactorGate>,
    notifier: Option<Arc<dyn Notifier>>,
}

/// What a right password leads to.
#[derive(Debug, Clone)]
pub enum LoginOutcome {
    /// Signed in: the session is open.
    SignedIn(SignedIn),
    /// The user turned two-factor on: no session yet, the code goes with this challenge.
    SecondFactor {
        /// Opaque, short-lived id of this half-finished sign-in.
        challenge: String,
    },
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
            second_factor: None,
            notifier: None,
        }
    }

    /// Asks users who turned two-factor on for a code before any session opens.
    // An add-on rather than a constructor argument: every route test builds a `Login` and
    // none of them is about two-factor.
    #[must_use]
    pub fn with_second_factor(mut self, gate: SecondFactorGate) -> Self {
        self.second_factor = Some(gate);
        self
    }

    /// Reports addresses that hit the failure limit (`sign_in_blocked`).
    #[must_use]
    pub fn with_notifier(mut self, notifier: Arc<dyn Notifier>) -> Self {
        self.notifier = Some(notifier);
        self
    }

    /// Unknown user and wrong password give the same `Unauthorized`.
    pub async fn execute(
        &self,
        username: &str,
        password: &str,
        client: IpAddr,
    ) -> Result<LoginOutcome, DomainError> {
        // Counted before checking, so parallel guesses cannot slip past the limit.
        let attempt = self.begin_attempt(client)?;
        let credentials = match Username::parse(username) {
            Ok(name) => self.users.find_credentials(&name).await?,
            Err(_) => None,
        };
        let hash = credentials.as_ref().map(|c| c.password_hash.as_str());
        if !self.hasher.verify(password, hash).await? {
            if attempt == MAX_FAILURES {
                self.report_blocked(client, username).await;
            }
            return Err(DomainError::Unauthorized);
        }
        let Some(credentials) = credentials else {
            return Err(DomainError::Unauthorized);
        };
        self.attempts().remove(&client);
        if let Some(gate) = &self.second_factor
            && let Some(challenge) = gate.challenge(&credentials.user).await?
        {
            return Ok(LoginOutcome::SecondFactor { challenge });
        }
        let signed_in = start_session(&*self.sessions, &*self.clock, &*self.tokens, credentials.user).await?;
        Ok(LoginOutcome::SignedIn(signed_in))
    }

    /// Tells the administrators once per block, at the failure that starts it.
    async fn report_blocked(&self, client: IpAddr, username: &str) {
        let Some(notifier) = &self.notifier else { return };
        let username: String = username.chars().take(64).collect();
        let n = NewNotification::new(
            Category::Security,
            Level::Warning,
            "sign_in_blocked",
            format!("{MAX_FAILURES} failed sign-ins from {client}; blocked for 15 minutes"),
        )
        .with("address", client)
        .with("username", username);
        notifier.notify(n).await;
    }

    /// Records an attempt from `client`, or refuses if it already failed too
    /// often. Gives the attempt's number inside the window.
    fn begin_attempt(&self, client: IpAddr) -> Result<usize, DomainError> {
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
        Ok(times.len())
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
        let outcome = f.login().execute("LUCAS", "secret-pass", HOME).await.unwrap();
        let LoginOutcome::SignedIn(signed_in) = outcome else {
            panic!("no second factor")
        };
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

    /// Keeps every notification.
    #[derive(Default)]
    struct Inbox(Mutex<Vec<NewNotification>>);

    #[async_trait::async_trait]
    impl Notifier for Inbox {
        async fn notify(&self, n: NewNotification) {
            self.0.lock().unwrap().push(n);
        }
    }

    #[tokio::test]
    async fn the_failure_that_starts_a_block_is_reported_once() {
        let f = Fakes::with_user("lucas", "secret-pass").await;
        let inbox = Arc::new(Inbox::default());
        let login = f.login().with_notifier(inbox.clone());
        for _ in 0..MAX_FAILURES + 2 {
            let _ = login.execute("lucas", "wrong-pass", HOME).await;
        }
        let sent = inbox.0.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].code, "sign_in_blocked");
        assert_eq!(sent[0].param("address"), Some("192.168.0.10"));
        assert_eq!(sent[0].param("username"), Some("lucas"));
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

    #[tokio::test]
    async fn two_factor_users_get_a_challenge_instead_of_a_session() {
        let f = crate::two_factor::fakes::TwoFactorFakes::enabled().await;
        let login = f.auth.login().with_second_factor(f.gate());
        let outcome = login.execute("lucas", "old-password", HOME).await.unwrap();
        let LoginOutcome::SecondFactor { challenge } = outcome else {
            panic!("signed in")
        };
        assert_eq!(challenge.len(), 64);
    }
}
