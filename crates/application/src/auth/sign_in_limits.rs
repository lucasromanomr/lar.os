//! Failed sign-in budgets: one per client network, and one shared by the whole internet.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, SystemTime};

use lar_domain::DomainError;
use lar_domain::auth::ClientNetwork;

/// Failed sign-ins allowed per client network inside [`WINDOW`].
pub(super) const MAX_FAILURES: usize = 5;
/// Failed sign-ins allowed inside [`WINDOW`] for all unknown internet networks together,
/// so guessing from many addresses gains nothing and cannot keep the hasher busy.
pub(super) const MAX_UNKNOWN_FAILURES: usize = 30;
/// How long a failed attempt is remembered.
pub(super) const WINDOW: Duration = Duration::from_secs(15 * 60);
/// How long a network someone signed in from stays out of the shared budget.
const KNOWN_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);

struct Attempt {
    at: SystemTime,
    username: String,
}

#[derive(Default)]
struct State {
    attempts: HashMap<ClientNetwork, Vec<Attempt>>,
    /// Networks with a right password, and when it was last typed.
    known: HashMap<ClientNetwork, SystemTime>,
}

/// Which limit an attempt just filled, if it fails too.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LastBefore {
    /// More attempts are left.
    Nothing,
    /// This network is blocked from here on.
    NetworkBlock,
    /// Every unknown internet network is blocked from here on.
    InternetBlock,
}

// shortcut: in memory and per process, so a restart forgets failures and known networks;
// persist if that matters.
/// Attempts counted before checking, so parallel guesses cannot slip past the limits.
#[derive(Clone, Default)]
pub(super) struct SignInLimits(Arc<Mutex<State>>);

impl SignInLimits {
    /// Records an attempt, or refuses it when its network, or the internet as a whole,
    /// already failed too often. The home network and networks someone signed in from never
    /// wait for strangers.
    pub(super) fn begin(
        &self,
        client: ClientNetwork,
        username: &str,
        now: SystemTime,
    ) -> Result<LastBefore, DomainError> {
        let mut state = self.lock();
        // A clock that went backwards counts the attempt as recent.
        let within = |at: SystemTime, limit| now.duration_since(at).unwrap_or_default() < limit;
        state.known.retain(|_, at| within(*at, KNOWN_FOR));
        state.attempts.retain(|_, all| {
            all.retain(|attempt| within(attempt.at, WINDOW));
            !all.is_empty()
        });
        let unknown = |network: &ClientNetwork| !network.is_local() && !state.known.contains_key(network);
        let shared = unknown(&client).then(|| {
            let failed = state.attempts.iter().filter(|(network, _)| unknown(network));
            failed.map(|(_, all)| all.len()).sum::<usize>()
        });
        let own = state.attempts.entry(client).or_default();
        if own.len() >= MAX_FAILURES || shared.is_some_and(|failed| failed >= MAX_UNKNOWN_FAILURES) {
            // An empty entry left here goes away with the next attempt.
            return Err(DomainError::RateLimited);
        }
        own.push(Attempt {
            at: now,
            username: username.to_owned(),
        });
        Ok(if shared == Some(MAX_UNKNOWN_FAILURES - 1) {
            LastBefore::InternetBlock
        } else if own.len() == MAX_FAILURES {
            LastBefore::NetworkBlock
        } else {
            LastBefore::Nothing
        })
    }

    /// Forgets the attempts on `username` after its right password, and remembers the network.
    /// Attempts on other accounts stay counted.
    pub(super) fn succeed(&self, client: ClientNetwork, username: &str, now: SystemTime) {
        let mut state = self.lock();
        if let Some(own) = state.attempts.get_mut(&client) {
            own.retain(|attempt| attempt.username != username);
        }
        if !client.is_local() {
            state.known.insert(client, now);
        }
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        // Every update leaves the maps usable, so a poisoned lock is still consistent.
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use std::net::{IpAddr, Ipv4Addr};

    use super::*;

    const NOW: SystemTime = SystemTime::UNIX_EPOCH;
    const HOME: IpAddr = IpAddr::V4(Ipv4Addr::new(192, 168, 0, 10));

    fn stranger(n: u8) -> ClientNetwork {
        ClientNetwork::of(IpAddr::V4(Ipv4Addr::new(203, 0, 113, n)))
    }

    #[test]
    fn many_addresses_share_one_budget() {
        let limits = SignInLimits::default();
        let traveller = stranger(200);
        limits.begin(traveller, "lucas", NOW).unwrap();
        limits.succeed(traveller, "lucas", NOW);
        for n in 1..MAX_UNKNOWN_FAILURES as u8 {
            assert_eq!(
                limits.begin(stranger(n), "lucas", NOW).unwrap(),
                LastBefore::Nothing
            );
        }
        assert_eq!(
            limits.begin(stranger(100), "lucas", NOW).unwrap(),
            LastBefore::InternetBlock
        );
        assert!(limits.begin(stranger(101), "lucas", NOW).is_err());
        // Neither the home nor a network someone signed in from waits for them.
        assert!(limits.begin(ClientNetwork::of(HOME), "lucas", NOW).is_ok());
        assert!(limits.begin(traveller, "lucas", NOW).is_ok());
        assert!(limits.begin(stranger(101), "lucas", NOW + WINDOW).is_ok());
    }

    #[test]
    fn an_ipv6_client_cannot_change_address_to_start_over() {
        let limits = SignInLimits::default();
        let client = |n: u16| ClientNetwork::of(IpAddr::from([0x2001, 0xdb8, 0, 0, n, 0, 0, 1]));
        for n in 1..MAX_FAILURES as u16 {
            assert_eq!(limits.begin(client(n), "a", NOW).unwrap(), LastBefore::Nothing);
        }
        assert_eq!(
            limits.begin(client(50), "a", NOW).unwrap(),
            LastBefore::NetworkBlock
        );
        assert!(limits.begin(client(51), "a", NOW).is_err());
    }

    #[test]
    fn signing_in_to_one_account_does_not_forgive_guesses_on_another() {
        let limits = SignInLimits::default();
        let home = ClientNetwork::of(HOME);
        for _ in 0..MAX_FAILURES - 1 {
            limits.begin(home, "admin", NOW).unwrap();
        }
        limits.begin(home, "member", NOW).unwrap();
        limits.succeed(home, "member", NOW);
        assert_eq!(
            limits.begin(home, "admin", NOW).unwrap(),
            LastBefore::NetworkBlock
        );
        limits.succeed(home, "admin", NOW);
        assert_eq!(limits.begin(home, "admin", NOW).unwrap(), LastBefore::Nothing);
    }
}
