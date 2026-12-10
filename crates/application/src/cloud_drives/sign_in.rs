//! The sign-in in progress, if any. At most one exists: `rclone authorize`
//! listens on a fixed local port, so starting a new sign-in cancels the
//! previous one (whatever drive it was for).

use std::sync::{Arc, Mutex, PoisonError};

use futures_util::lock::Mutex as AsyncMutex;
use lar_domain::DomainError;
use lar_domain::cloud_drives::{
    AuthCallback, AuthorizationPrompt, Authorizer, CloudDriveId, CloudProvider, OAuthClient,
    PendingAuthorization,
};

/// A started sign-in and what is needed to finish it.
#[derive(Debug)]
pub(super) struct Started {
    pub drive: CloudDriveId,
    pub pending: Box<dyn PendingAuthorization>,
    /// The user's own OAuth client, which must also go to the rclone config.
    pub client: Option<OAuthClient>,
}

/// The single sign-in slot.
#[derive(Debug, Clone, Default)]
pub(super) struct SignIns {
    // Plain mutex: held only to look at, put or take the slot, never across an await.
    slot: Arc<Mutex<Option<Started>>>,
    // Async: serialises `begin`, which awaits rclone. Without it, two starts
    // could each wait for the port the other's process holds.
    begin: Arc<AsyncMutex<()>>,
}

impl SignIns {
    fn with<T>(&self, f: impl FnOnce(&mut Option<Started>) -> T) -> T {
        // The slot is replaced whole; a panic elsewhere cannot leave it half-written.
        f(&mut self.slot.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// Cancels any running sign-in, then starts one for `drive`.
    pub async fn begin(
        &self,
        authorizer: &dyn Authorizer,
        drive: CloudDriveId,
        provider: CloudProvider,
        client: Option<OAuthClient>,
    ) -> Result<AuthorizationPrompt, DomainError> {
        let _serial = self.begin.lock().await;
        // Dropped outside the slot lock: dropping stops the old rclone process.
        let previous = self.with(Option::take);
        drop(previous);
        let pending = authorizer.begin(provider, client.as_ref()).await?;
        let prompt = pending.prompt().clone();
        let replaced = self.with(|slot| {
            slot.replace(Started {
                drive,
                pending,
                client,
            })
        });
        drop(replaced);
        Ok(prompt)
    }

    /// Takes the sign-in of `drive` when `pasted` is a valid answer to it.
    /// A wrong answer leaves the sign-in in place so the user can paste again.
    pub fn take(&self, drive: CloudDriveId, pasted: &str) -> Result<(Started, AuthCallback), DomainError> {
        self.with(|slot| {
            let Some(started) = slot.as_ref().filter(|s| s.drive == drive) else {
                return Err(DomainError::Conflict(
                    "no sign-in is waiting for this drive; start again".into(),
                ));
            };
            let callback = AuthCallback::parse(pasted, &started.pending.prompt().state)?;
            match slot.take() {
                Some(started) => Ok((started, callback)),
                None => Err(DomainError::Conflict("the sign-in was cancelled".into())),
            }
        })
    }

    /// Cancels the sign-in of `drive`, if it is the one running.
    pub fn cancel(&self, drive: CloudDriveId) {
        let taken = self.with(|slot| {
            if slot.as_ref().is_some_and(|s| s.drive == drive) {
                slot.take()
            } else {
                None
            }
        });
        drop(taken);
    }
}
