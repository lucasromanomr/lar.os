//! Bounded, one-use tickets for moving a browser session to an app host.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SessionDigest, SessionToken, TokenSource};
use lar_domain::gateway::Hostname;

const TTL: Duration = Duration::from_secs(30);
const CAPACITY: usize = 1024;

/// Claims bound to a ticket before it can create a host-scoped session.
#[derive(Debug)]
pub struct AppEntryTicket {
    /// Host the browser must present the ticket to.
    pub host: Hostname,
    /// Revision of the directory that authorized the ticket.
    pub revision: i64,
    /// The browser's state-cookie digest.
    pub state: SessionDigest,
    /// Digest of the LarOS session from which this ticket was issued.
    pub parent: SessionDigest,
}

struct PendingTicket {
    expires: SystemTime,
    claims: AppEntryTicket,
}

/// Short-lived ticket registry shared by all tunnel handlers in one server.
#[derive(Clone)]
pub struct AppEntryTickets {
    entries: Arc<Mutex<HashMap<SessionDigest, PendingTicket>>>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
}

impl fmt::Debug for AppEntryTickets {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AppEntryTickets").finish_non_exhaustive()
    }
}

impl AppEntryTickets {
    /// Shares one registry across requests and uses injected time and randomness.
    pub fn new(clock: Arc<dyn Clock>, tokens: Arc<dyn TokenSource>) -> Self {
        Self {
            entries: Arc::default(),
            clock,
            tokens,
        }
    }

    /// Issues a ticket and keeps only its digest.
    pub fn issue(&self, claims: AppEntryTicket) -> Result<SessionToken, DomainError> {
        let token = self.tokens.new_token()?;
        let digest = SessionDigest::of(&token);
        let now = self.clock.now();
        let mut entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.retain(|_, ticket| ticket.expires > now);
        if entries.len() >= CAPACITY || entries.contains_key(&digest) {
            return Err(DomainError::Unavailable("app entry tickets"));
        }
        entries.insert(
            digest,
            PendingTicket {
                expires: now + TTL,
                claims,
            },
        );
        Ok(token)
    }

    /// Consumes first, so a bad host or missing browser state never permits retry.
    pub fn take(&self, token: &SessionToken) -> Option<AppEntryTicket> {
        let now = self.clock.now();
        let ticket = self
            .entries
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&SessionDigest::of(token))?;
        (ticket.expires > now).then_some(ticket.claims)
    }

    /// Whether another tab is still finishing an entry for the same browser state.
    pub fn pending(&self, host: &Hostname, state: &SessionDigest) -> bool {
        let now = self.clock.now();
        let entries = self.entries.lock().unwrap_or_else(PoisonError::into_inner);
        entries.values().any(|ticket| {
            ticket.expires > now && &ticket.claims.host == host && &ticket.claims.state == state
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Default)]
    struct TestClock(AtomicU64);

    impl Clock for TestClock {
        fn now(&self) -> SystemTime {
            SystemTime::UNIX_EPOCH + Duration::from_secs(self.0.load(Ordering::Relaxed))
        }
    }

    #[derive(Default)]
    struct Tokens(AtomicU64);

    impl TokenSource for Tokens {
        fn new_token(&self) -> Result<SessionToken, DomainError> {
            let mut bytes = [0; 32];
            bytes[..8].copy_from_slice(&self.0.fetch_add(1, Ordering::Relaxed).to_le_bytes());
            Ok(SessionToken::from_bytes(bytes))
        }
    }

    fn claims() -> AppEntryTicket {
        AppEntryTicket {
            host: Hostname::parse("app.example.com").unwrap(),
            revision: 0,
            state: SessionDigest::from_bytes([1; 32]),
            parent: SessionDigest::from_bytes([2; 32]),
        }
    }

    #[test]
    fn the_store_is_bounded_and_expiration_frees_the_slots() {
        let clock = Arc::new(TestClock::default());
        let tickets = AppEntryTickets::new(clock.clone(), Arc::new(Tokens::default()));
        let old = tickets.issue(claims()).unwrap();
        for _ in 1..CAPACITY {
            tickets.issue(claims()).unwrap();
        }
        assert!(matches!(
            tickets.issue(claims()),
            Err(DomainError::Unavailable(_))
        ));
        clock.0.store(TTL.as_secs(), Ordering::Relaxed);
        assert!(tickets.take(&old).is_none());
        assert!(tickets.issue(claims()).is_ok());
    }

    #[test]
    fn only_one_of_two_threads_can_consume_a_ticket() {
        let tickets = AppEntryTickets::new(Arc::new(TestClock::default()), Arc::new(Tokens::default()));
        let token = tickets.issue(claims()).unwrap();
        let start = std::sync::Barrier::new(2);
        std::thread::scope(|region| {
            let take = || {
                start.wait();
                tickets.take(&token).is_some()
            };
            let first = region.spawn(take);
            let second = region.spawn(take);
            assert_ne!(first.join().unwrap(), second.join().unwrap());
        });
    }
}
