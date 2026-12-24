//! Serialized access to the shared Cloudflare credential.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use futures_channel::{mpsc, oneshot};
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::certificates::ApiToken;
use lar_domain::cloudflare::{
    CloudflareCredential, CloudflareCredentialStore, CloudflareOAuth, CredentialStatus, OAuthGrant,
};
use lar_domain::notifications::Notifier;

use super::CredentialWorker;

/// Handle shared by Cloudflare tunnel and DNS use cases. The worker owns all mutations.
#[derive(Clone)]
pub struct CredentialService {
    sender: Arc<Mutex<mpsc::Sender<Command>>>,
    store: Arc<dyn CloudflareCredentialStore>,
}

impl std::fmt::Debug for CredentialService {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CredentialService").finish_non_exhaustive()
    }
}

pub(super) enum Command {
    Token(oneshot::Sender<Result<Option<ApiToken>, DomainError>>),
    KeepAlive(oneshot::Sender<Result<bool, DomainError>>),
    ReplaceGrant(OAuthGrant, oneshot::Sender<Result<(), DomainError>>),
    ReplaceKey(ApiToken, oneshot::Sender<Result<(), DomainError>>),
    Disconnect(oneshot::Sender<Result<(), DomainError>>),
    Forget(oneshot::Sender<Result<(), DomainError>>),
}

impl CredentialService {
    /// Creates the handle and its single worker. Run the worker in a server task.
    pub fn new(
        store: Arc<dyn CloudflareCredentialStore>,
        oauth: Arc<dyn CloudflareOAuth>,
        clock: Arc<dyn Clock>,
        notifier: Arc<dyn Notifier>,
    ) -> (Self, CredentialWorker) {
        let (sender, receiver) = mpsc::channel(32);
        (
            Self {
                sender: Arc::new(Mutex::new(sender)),
                store: store.clone(),
            },
            CredentialWorker::new(store, oauth, clock, notifier, receiver),
        )
    }

    /// Saves a new grant in place of the current credential.
    pub async fn replace_grant(&self, grant: OAuthGrant) -> Result<(), DomainError> {
        self.request(|reply| Command::ReplaceGrant(grant, reply)).await
    }

    /// Removes only the grant and tries to revoke it.
    pub async fn disconnect(&self) -> Result<(), DomainError> {
        self.request(Command::Disconnect).await
    }

    /// Rotates a grant that has not been refreshed for more than a day.
    pub async fn keep_alive(&self) -> Result<bool, DomainError> {
        self.request(Command::KeepAlive).await
    }

    async fn request<T>(
        &self,
        command: impl FnOnce(oneshot::Sender<Result<T, DomainError>>) -> Command,
    ) -> Result<T, DomainError> {
        let (reply, response) = oneshot::channel();
        // One sender keeps the queue bounded. The synchronous guard is gone before waiting.
        self.sender
            .lock()
            .map_err(|_| worker_unavailable())?
            .try_send(command(reply))
            .map_err(|_| worker_unavailable())?;
        response.await.map_err(|_| worker_unavailable())?
    }
}

fn worker_unavailable() -> DomainError {
    DomainError::Unavailable("Cloudflare credential worker")
}

#[async_trait]
impl CloudflareCredential for CredentialService {
    async fn token(&self) -> Result<Option<ApiToken>, DomainError> {
        self.request(Command::Token).await
    }

    async fn status(&self) -> Result<CredentialStatus, DomainError> {
        // Status remains available while a refresh is in flight or its save is failing.
        Ok(self.store.load().await?.status())
    }

    async fn replace_key(&self, key: &ApiToken) -> Result<(), DomainError> {
        self.request(|reply| Command::ReplaceKey(key.clone(), reply))
            .await
    }

    async fn forget(&self) -> Result<(), DomainError> {
        self.request(Command::Forget).await
    }
}
