use std::net::IpAddr;
use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::auth::{
    ClientNetwork, Clock, PasswordHasher, SessionReach, SessionStore, TokenSource, UserRepository, Username,
};
use lar_domain::notifications::{Category, Level, NewNotification, Notifier};

use super::sign_in_limits::{LastBefore, MAX_FAILURES, MAX_UNKNOWN_FAILURES, SignInLimits};
use super::{SignedIn, start_session};
use crate::two_factor::SecondFactorGate;

/// Use case: sign in with username and password, limited per client network and
/// for the internet as a whole (see [`SignInLimits`]).
#[derive(Clone)]
pub struct Login {
    users: Arc<dyn UserRepository>,
    hasher: Arc<dyn PasswordHasher>,
    sessions: Arc<dyn SessionStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
    limits: SignInLimits,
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
            limits: SignInLimits::default(),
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

    /// Reports networks that hit the failure limit (`sign_in_blocked`), and guessing from
    /// many internet addresses at once (`sign_in_blocked_internet`).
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
        reach: SessionReach,
    ) -> Result<LoginOutcome, DomainError> {
        // Counted before checking, so parallel guesses cannot slip past the limit.
        let client = ClientNetwork::of(client);
        let name = Username::parse(username).ok();
        // Names no account can have share one count; the notification shows what was typed.
        let account = name.as_ref().map_or("", Username::as_str);
        let last_before = self.limits.begin(client, account, self.clock.now())?;
        let credentials = match &name {
            Some(name) => self.users.find_credentials(name).await?,
            None => None,
        };
        let hash = credentials.as_ref().map(|c| c.password_hash.as_str());
        if !self.hasher.verify(password, hash).await? {
            self.report(last_before, client, username).await;
            return Err(DomainError::Unauthorized);
        }
        let Some(credentials) = credentials else {
            return Err(DomainError::Unauthorized);
        };
        self.limits.succeed(client, account, self.clock.now());
        if let Some(gate) = &self.second_factor
            && let Some(challenge) = gate.challenge(&credentials.user).await?
        {
            return Ok(LoginOutcome::SecondFactor { challenge });
        }
        let signed_in = start_session(
            &*self.sessions,
            &*self.clock,
            &*self.tokens,
            credentials.user,
            reach,
        )
        .await?;
        Ok(LoginOutcome::SignedIn(signed_in))
    }

    /// Tells the administrators once per block, at the failure that starts it.
    async fn report(&self, last_before: LastBefore, client: ClientNetwork, username: &str) {
        let Some(notifier) = &self.notifier else { return };
        let (code, message) = match last_before {
            LastBefore::Nothing => return,
            LastBefore::NetworkBlock => (
                "sign_in_blocked",
                format!("{MAX_FAILURES} failed sign-ins from {client}; blocked for 15 minutes"),
            ),
            LastBefore::InternetBlock => (
                "sign_in_blocked_internet",
                format!(
                    "{MAX_UNKNOWN_FAILURES} failed sign-ins from the internet; new networks wait 15 minutes"
                ),
            ),
        };
        let username: String = username.chars().take(64).collect();
        let n = NewNotification::new(Category::Security, Level::Warning, code, message)
            .with("address", client)
            .with("username", username);
        notifier.notify(n).await;
    }
}

#[cfg(test)]
mod tests {
    use std::net::Ipv4Addr;
    use std::sync::{LazyLock, Mutex};

    use super::super::sign_in_limits::WINDOW;
    use super::*;
    use crate::auth::fakes::{Fakes, random_password};

    static PASSWORD: LazyLock<String> = LazyLock::new(random_password);
    static WRONG: LazyLock<String> = LazyLock::new(random_password);
    const HOME: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 0, 10));
    const OTHER: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 0, 11));

    #[tokio::test]
    async fn right_password_signs_in() {
        let f = Fakes::with_user("lucas", &PASSWORD).await;
        let outcome = f
            .login()
            .execute("LUCAS", &PASSWORD, HOME, SessionReach::Home)
            .await
            .unwrap();
        let LoginOutcome::SignedIn(signed_in) = outcome else {
            panic!("no second factor")
        };
        assert_eq!(signed_in.user.username.as_str(), "lucas");
        assert!(f.authenticate().execute(&signed_in.token).await.is_ok());
    }

    #[tokio::test]
    async fn wrong_password_and_unknown_user_look_the_same() {
        let f = Fakes::with_user("lucas", &PASSWORD).await;
        let login = f.login();
        let wrong = login
            .execute("lucas", &WRONG, HOME, SessionReach::Home)
            .await
            .unwrap_err();
        let unknown = login
            .execute("ghost", &PASSWORD, HOME, SessionReach::Home)
            .await
            .unwrap_err();
        let invalid = login
            .execute("!", &PASSWORD, HOME, SessionReach::Home)
            .await
            .unwrap_err();
        for err in [wrong, unknown, invalid] {
            assert!(matches!(err, DomainError::Unauthorized));
        }
    }

    #[tokio::test]
    async fn five_failures_lock_the_client_out() {
        let f = Fakes::with_user("lucas", &PASSWORD).await;
        let login = f.login();
        for _ in 0..MAX_FAILURES {
            let err = login
                .execute("lucas", &WRONG, HOME, SessionReach::Home)
                .await
                .unwrap_err();
            assert!(matches!(err, DomainError::Unauthorized));
        }
        // Even the right password is refused while locked out.
        let err = login
            .execute("lucas", &PASSWORD, HOME, SessionReach::Home)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::RateLimited));
        // Another client is not affected.
        assert!(
            login
                .execute("lucas", &PASSWORD, OTHER, SessionReach::Home)
                .await
                .is_ok()
        );
        // The window passes and the client may try again.
        f.clock.advance(WINDOW);
        assert!(
            login
                .execute("lucas", &PASSWORD, HOME, SessionReach::Home)
                .await
                .is_ok()
        );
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
        let f = Fakes::with_user("lucas", &PASSWORD).await;
        let inbox = Arc::new(Inbox::default());
        let login = f.login().with_notifier(inbox.clone());
        for _ in 0..MAX_FAILURES + 2 {
            let _ = login.execute("lucas", &WRONG, HOME, SessionReach::Home).await;
        }
        let sent = inbox.0.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].code, "sign_in_blocked");
        assert_eq!(sent[0].param("address"), Some("192.168.0.10"));
        assert_eq!(sent[0].param("username"), Some("lucas"));
    }

    #[tokio::test]
    async fn guessing_from_many_addresses_is_reported_and_stopped() {
        let f = Fakes::with_user("lucas", &PASSWORD).await;
        let inbox = Arc::new(Inbox::default());
        let login = f.login().with_notifier(inbox.clone());
        let stranger = |n: usize| IpAddr::V4(Ipv4Addr::new(203, 0, 113, n as u8));
        for n in 0..MAX_UNKNOWN_FAILURES {
            let err = login
                .execute("lucas", &WRONG, stranger(n), SessionReach::Home)
                .await
                .unwrap_err();
            assert!(matches!(err, DomainError::Unauthorized));
        }
        let err = login
            .execute("lucas", &PASSWORD, stranger(99), SessionReach::Home)
            .await
            .unwrap_err();
        assert!(matches!(err, DomainError::RateLimited));
        assert!(
            login
                .execute("lucas", &PASSWORD, HOME, SessionReach::Home)
                .await
                .is_ok()
        );
        let sent = inbox.0.lock().unwrap();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].code, "sign_in_blocked_internet");
    }

    #[tokio::test]
    async fn success_resets_the_count() {
        let f = Fakes::with_user("lucas", &PASSWORD).await;
        let login = f.login();
        for _ in 0..MAX_FAILURES - 1 {
            let _ = login.execute("lucas", &WRONG, HOME, SessionReach::Home).await;
        }
        login
            .execute("lucas", &PASSWORD, HOME, SessionReach::Home)
            .await
            .unwrap();
        for _ in 0..MAX_FAILURES - 1 {
            let _ = login.execute("lucas", &WRONG, HOME, SessionReach::Home).await;
        }
        assert!(
            login
                .execute("lucas", &PASSWORD, HOME, SessionReach::Home)
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn two_factor_users_get_a_challenge_instead_of_a_session() {
        let f = crate::two_factor::fakes::TwoFactorFakes::enabled().await;
        let login = f.auth.login().with_second_factor(f.gate());
        f.auth.users.0.lock().unwrap()[0].password_hash = format!("hashed:{}", *PASSWORD);
        let outcome = login
            .execute("lucas", &PASSWORD, HOME, SessionReach::Home)
            .await
            .unwrap();
        let LoginOutcome::SecondFactor { challenge } = outcome else {
            panic!("signed in")
        };
        assert_eq!(challenge.len(), 64);
    }
}
