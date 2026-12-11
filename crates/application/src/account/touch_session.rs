use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::account::{SessionClient, SessionDirectory};
use lar_domain::auth::{Clock, SessionToken};

/// A session's last use is written at most this often (plus whenever its client changes).
const EVERY: Duration = Duration::from_secs(60);

/// Use case: remember when and from where a session was last used, for the sessions list.
/// Runs on every signed-in request, so it writes to the database at most once a minute
/// per session and browser.
#[derive(Clone)]
pub struct TouchSession {
    sessions: Arc<dyn SessionDirectory>,
    clock: Arc<dyn Clock>,
    // shortcut: per process; after a restart each session writes once more.
    recent: Arc<Mutex<HashMap<SessionToken, (SystemTime, SessionClient)>>>,
}

impl std::fmt::Debug for TouchSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TouchSession").finish_non_exhaustive()
    }
}

impl TouchSession {
    pub fn new(sessions: Arc<dyn SessionDirectory>, clock: Arc<dyn Clock>) -> Self {
        Self {
            sessions,
            clock,
            recent: Arc::default(),
        }
    }

    pub async fn execute(&self, token: &SessionToken, client: SessionClient) -> Result<(), DomainError> {
        let now = self.clock.now();
        if !self.due(token, &client, now) {
            return Ok(());
        }
        self.sessions.touch(token, &client, now).await
    }

    /// Whether to write now; records the write when it is due.
    fn due(&self, token: &SessionToken, client: &SessionClient, now: SystemTime) -> bool {
        let mut recent = self.recent.lock().unwrap_or_else(PoisonError::into_inner);
        let fresh = |at: &SystemTime| now.duration_since(*at).unwrap_or_default() < EVERY;
        recent.retain(|_, (at, _)| fresh(at));
        if recent.get(token).is_some_and(|(_, seen)| seen == client) {
            return false;
        }
        recent.insert(token.clone(), (now, client.clone()));
        true
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;
    use crate::account::fakes::AccountFakes;

    fn client(last: u8) -> SessionClient {
        SessionClient::new(Some("Safari"), Some(IpAddr::V4(Ipv4Addr::new(10, 0, 0, last))))
    }

    #[tokio::test]
    async fn writes_once_a_minute_or_when_the_client_changes() {
        let f = AccountFakes::default();
        let token = f.open_session(1, 1);
        let touch = TouchSession::new(f.sessions.clone(), f.clock.clone());
        touch.execute(&token, client(1)).await.unwrap();
        touch.execute(&token, client(1)).await.unwrap();
        assert_eq!(f.sessions.touches(), 1);
        touch.execute(&token, client(2)).await.unwrap();
        assert_eq!(f.sessions.touches(), 2);
        f.clock.advance(EVERY);
        touch.execute(&token, client(2)).await.unwrap();
        assert_eq!(f.sessions.touches(), 3);
    }
}
