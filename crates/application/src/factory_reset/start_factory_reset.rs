use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::apps::{AppRepository, ComposeRunner};
use lar_domain::auth::{PasswordHasher, User, UserRepository};
use lar_domain::factory_reset::{BackupName, OldState, ResetStager, ServerRestart};

use crate::cloudflare::ForgetCloudflare;

/// What the factory reset reaches: the account to check the password
/// against, the apps to take down, the Cloudflare connection to drop, and the
/// server to stage and restart.
pub struct FactoryResetPorts {
    pub users: Arc<dyn UserRepository>,
    pub hasher: Arc<dyn PasswordHasher>,
    pub apps: Arc<dyn AppRepository>,
    pub compose: Arc<dyn ComposeRunner>,
    pub cloudflare: ForgetCloudflare,
    pub stager: Arc<dyn ResetStager>,
    pub restart: Arc<dyn ServerRestart>,
}

impl std::fmt::Debug for FactoryResetPorts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FactoryResetPorts").finish_non_exhaustive()
    }
}

/// Use case: erase LarOS's own state (accounts, settings, apps) but keep the
/// user's files. The old state is kept as a backup folder, unless asked otherwise.
#[derive(Clone)]
pub struct FactoryReset {
    ports: Arc<FactoryResetPorts>,
    /// Set once a reset is staged: the server is going down, nothing else may start one.
    started: Arc<AtomicBool>,
}

impl std::fmt::Debug for FactoryReset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FactoryReset").finish_non_exhaustive()
    }
}

impl FactoryReset {
    pub fn new(ports: FactoryResetPorts) -> Self {
        Self {
            ports: Arc::new(ports),
            started: Arc::default(),
        }
    }

    /// Checks `password` against `user`'s own and stages the reset. From the
    /// moment this succeeds the next start erases the state, so the caller
    /// should [`PendingReset::run`] right after answering.
    ///
    /// No attempt counter: only a signed-in user gets here, and every guess
    /// costs a full argon2 check.
    pub async fn execute(
        &self,
        user: &User,
        password: &str,
        old: OldState,
    ) -> Result<PendingReset, DomainError> {
        let p = &self.ports;
        let hash = p
            .users
            .find_credentials(&user.username)
            .await?
            .map(|c| c.password_hash);
        if !p.hasher.verify(password, hash.as_deref()).await? {
            return Err(DomainError::invalid(
                "factory_reset_wrong_password",
                "the password does not match the signed-in account",
            ));
        }
        // One atomic step: of two requests racing, exactly one stages the reset.
        if self
            .started
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .is_err()
        {
            return Err(DomainError::conflict(
                "factory_reset_running",
                "a factory reset is already running",
            ));
        }
        let backup = match p.stager.stage(old).await {
            Ok(backup) => backup,
            Err(e) => {
                self.started.store(false, Ordering::Release);
                return Err(e);
            }
        };
        tracing::warn!(user = %user.username, %backup, "factory reset staged");
        Ok(PendingReset {
            ports: self.ports.clone(),
            backup,
            old,
        })
    }
}

/// A staged reset: the apps still run and the server has not restarted yet.
pub struct PendingReset {
    ports: Arc<FactoryResetPorts>,
    backup: BackupName,
    old: OldState,
}

impl std::fmt::Debug for PendingReset {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PendingReset")
            .field("backup", &self.backup)
            .finish_non_exhaustive()
    }
}

impl PendingReset {
    /// The folder, under the data folder's `backups`, that keeps the old state.
    /// `None` when the old state is erased too.
    pub fn backup(&self) -> Option<&BackupName> {
        (self.old == OldState::Keep).then_some(&self.backup)
    }

    /// Leaves Cloudflare first, so the server that comes back without accounts is not
    /// on the internet and its backup holds no working key. Then takes every app's
    /// containers down (keeping their data and volumes) and restarts the server, which erases the state as it starts. An app that
    /// will not stop is logged and skipped: the reset is staged already, and
    /// its compose file stays in the backup.
    pub async fn run(self) {
        let p = &self.ports;
        p.cloudflare.execute().await;
        match p.apps.list().await {
            Ok(apps) => {
                for app in apps {
                    if let Err(e) = p.compose.down(&app.id.project(), None, false).await {
                        tracing::warn!(app = %app.id, error = %e, "factory reset: app did not stop");
                    }
                }
            }
            Err(e) => tracing::warn!(error = %e, "factory reset: could not list the apps"),
        }
        tracing::warn!(backup = %self.backup, "factory reset: restarting to erase the state");
        p.restart.restart();
    }
}
