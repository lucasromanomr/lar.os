use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, TokenSource};
use lar_domain::network::{
    ChangeGuard, ChangeKind, ChangeToken, Checkpoint, InterfaceName, PendingChange, PrimaryLink,
    PrimaryLinkStore,
};

/// How long the browser has to confirm a change before the network manager undoes it.
pub const ROLLBACK_AFTER: Duration = Duration::from_secs(60);

/// Serialises every network change and keeps the one change waiting for
/// confirmation. Shared (cloned) by all network use cases.
///
/// Concurrency: the slot sits behind a std `Mutex` that is only held for a few
/// synchronous lines, never across an `.await`. A change marks the slot `Busy`
/// for its whole async run; anyone else gets `Conflict` at once instead of
/// queueing. A [`Reservation`] frees the slot when dropped, so a cancelled
/// request cannot leave it stuck.
#[derive(Clone)]
pub struct ChangeCoordinator {
    inner: Arc<Inner>,
}

struct Inner {
    guard: Arc<dyn ChangeGuard>,
    store: Arc<dyn PrimaryLinkStore>,
    clock: Arc<dyn Clock>,
    tokens: Arc<dyn TokenSource>,
    slot: Mutex<Slot>,
}

enum Slot {
    Idle,
    /// A change (or a confirmation, or the background re-apply) is running.
    Busy,
    Pending(Held),
}

struct Held {
    token: ChangeToken,
    kind: ChangeKind,
    expires_at: std::time::SystemTime,
    checkpoint: Checkpoint,
    /// Saved only once confirmed, so the background re-apply never fights a rollback.
    persist: Option<PrimaryLink>,
}

impl std::fmt::Debug for ChangeCoordinator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ChangeCoordinator").finish_non_exhaustive()
    }
}

impl ChangeCoordinator {
    pub fn new(
        guard: Arc<dyn ChangeGuard>,
        store: Arc<dyn PrimaryLinkStore>,
        clock: Arc<dyn Clock>,
        tokens: Arc<dyn TokenSource>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                guard,
                store,
                clock,
                tokens,
                slot: Mutex::new(Slot::Idle),
            }),
        }
    }

    /// Takes the slot for one change, or `Conflict` if another change runs or waits.
    /// A pending change whose window has passed is dropped (and rolled back, in case
    /// the network manager has not done it yet).
    pub async fn begin(&self) -> Result<Reservation, DomainError> {
        let stale = {
            let now = self.inner.clock.now();
            let mut slot = self.inner.slot();
            match &*slot {
                Slot::Busy => {
                    return Err(DomainError::Conflict(
                        "another network change is being applied".into(),
                    ));
                }
                Slot::Pending(held) if now < held.expires_at => {
                    return Err(DomainError::Conflict(
                        "another network change is waiting for confirmation".into(),
                    ));
                }
                _ => {}
            }
            match std::mem::replace(&mut *slot, Slot::Busy) {
                Slot::Pending(held) => Some(held.checkpoint),
                _ => None,
            }
        };
        let reservation = Reservation {
            inner: self.inner.clone(),
        };
        if let Some(checkpoint) = stale {
            // Usually already gone; either way the old change must not stay.
            let _ = self.inner.guard.rollback(&checkpoint).await;
        }
        Ok(reservation)
    }

    /// Keeps the pending change if `token` is its token and its window is open.
    pub async fn confirm(&self, token: &ChangeToken) -> Result<(), DomainError> {
        let held = {
            let now = self.inner.clock.now();
            let mut slot = self.inner.slot();
            match &*slot {
                Slot::Pending(held) if held.token.matches(token) && now < held.expires_at => {}
                _ => return Err(DomainError::NotFound("pending network change".into())),
            }
            match std::mem::replace(&mut *slot, Slot::Busy) {
                Slot::Pending(held) => held,
                // Unreachable: checked above under the same lock.
                _ => return Err(DomainError::NotFound("pending network change".into())),
            }
        };
        let _reservation = Reservation {
            inner: self.inner.clone(),
        };
        match self.inner.guard.confirm(&held.checkpoint).await {
            Err(DomainError::NotFound(_)) => {
                return Err(DomainError::Conflict(
                    "the change was already undone; apply it again".into(),
                ));
            }
            other => other?,
        }
        // Still holding the slot: the background re-apply cannot run between
        // keeping the change and saving it.
        if let Some(link) = &held.persist {
            self.inner.store.save(link).await?;
        }
        Ok(())
    }

    /// The change waiting for confirmation and the time left, if any.
    pub fn pending(&self) -> Option<(ChangeKind, Duration)> {
        let now = self.inner.clock.now();
        match &*self.inner.slot() {
            Slot::Pending(held) => held
                .expires_at
                .duration_since(now)
                .ok()
                .filter(|left| !left.is_zero())
                .map(|left| (held.kind, left)),
            _ => None,
        }
    }

    pub(super) fn store(&self) -> &dyn PrimaryLinkStore {
        &*self.inner.store
    }
}

impl Inner {
    fn slot(&self) -> MutexGuard<'_, Slot> {
        // Every update is a single assignment, so the value is whole even after a panic.
        self.slot.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Exclusive right to change the network until dropped or applied.
pub struct Reservation {
    inner: Arc<Inner>,
}

impl std::fmt::Debug for Reservation {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reservation").finish_non_exhaustive()
    }
}

impl Reservation {
    /// Creates a restore point over `devices`, runs `change`, and leaves it pending.
    /// If `change` fails the restore point is rolled back at once.
    pub async fn apply<F>(
        self,
        kind: ChangeKind,
        devices: &[InterfaceName],
        persist: Option<PrimaryLink>,
        change: F,
    ) -> Result<PendingChange, DomainError>
    where
        F: Future<Output = Result<(), DomainError>>,
    {
        // Drawn first so nothing can fail between applying and handing out the token.
        let token = ChangeToken::from_bytes(*self.inner.tokens.new_token()?.as_bytes());
        // Taken before the restore point exists, so this window always closes
        // before the network manager's own timer fires.
        let expires_at = self.inner.clock.now() + ROLLBACK_AFTER;
        let checkpoint = self.inner.guard.create(devices, ROLLBACK_AFTER).await?;
        if let Err(e) = change.await {
            let _ = self.inner.guard.rollback(&checkpoint).await;
            return Err(e);
        }
        *self.inner.slot() = Slot::Pending(Held {
            token: token.clone(),
            kind,
            expires_at,
            checkpoint,
            persist,
        });
        Ok(PendingChange {
            token,
            kind,
            expires_at,
        })
    }
}

impl Drop for Reservation {
    fn drop(&mut self) {
        let mut slot = self.inner.slot();
        if matches!(*slot, Slot::Busy) {
            *slot = Slot::Idle;
        }
    }
}
