use std::sync::Arc;

use futures_util::lock::{Mutex, MutexGuard};
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::shares::{
    ConfigValue, IncludeChange, ResolvedShare, ResolvedTimeMachine, SambaConfig, SambaService, SambaSetup,
    SambaStatus, ShareFolders, ShareSpec, ShareStore, TimeMachine, render_config,
};

/// Shared by every shares use case: the ports, and the one lock that
/// serialises changes.
///
/// Concurrency: a change holds the async lock from reading the current shares
/// to reloading Samba, across awaits on purpose (it never blocks a thread).
/// So two changes never interleave: the database and the include file always
/// move together, and the last file written is the render of the last saved
/// state. Reads (`status`, listing) do not take the lock.
#[derive(Clone)]
pub struct SharesCoordinator {
    inner: Arc<Inner>,
}

struct Inner {
    store: Arc<dyn ShareStore>,
    folders: Arc<dyn ShareFolders>,
    config: Arc<dyn SambaConfig>,
    service: Arc<dyn SambaService>,
    lock: Mutex<()>,
}

/// A rendered (and, with Samba present, validated) include file, ready to install.
#[derive(Debug)]
pub(super) struct Prepared {
    text: String,
    installed: bool,
}

impl std::fmt::Debug for SharesCoordinator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharesCoordinator").finish_non_exhaustive()
    }
}

impl SharesCoordinator {
    pub fn new(
        store: Arc<dyn ShareStore>,
        folders: Arc<dyn ShareFolders>,
        config: Arc<dyn SambaConfig>,
        service: Arc<dyn SambaService>,
    ) -> Self {
        Self {
            inner: Arc::new(Inner {
                store,
                folders,
                config,
                service,
                lock: Mutex::new(()),
            }),
        }
    }

    /// Waits for any other change to finish. Hold the guard for the whole change.
    pub(super) async fn lock(&self) -> MutexGuard<'_, ()> {
        self.inner.lock.lock().await
    }

    pub(super) fn store(&self) -> &dyn ShareStore {
        self.inner.store.as_ref()
    }

    /// The folder a share is about to point at must exist inside the files root.
    /// Problems are the client's to fix, so they come back as `Invalid`.
    pub(super) async fn check_folder(&self, path: &RelativePath) -> Result<(), DomainError> {
        let shown = if path.is_root() { "/" } else { path.as_str() };
        match self.inner.folders.resolve(path).await {
            Ok(absolute) => ConfigValue::parse(&absolute).map(|_| ()),
            Err(DomainError::NotFound(_)) => {
                Err(DomainError::Invalid(format!("folder {shown} does not exist")))
            }
            Err(DomainError::Forbidden) => Err(DomainError::Invalid(format!(
                "folder {shown} leads outside the files root"
            ))),
            Err(e) => Err(e),
        }
    }

    /// Renders the include file for this state and, when Samba is installed,
    /// has Samba check it. A share whose folder has gone missing since it was
    /// saved is left out (with a warning) so it cannot block every other change.
    pub(super) async fn prepare(
        &self,
        shares: &[ShareSpec],
        time_machine: &TimeMachine,
    ) -> Result<Prepared, DomainError> {
        let mut resolved = Vec::with_capacity(shares.len());
        for spec in shares {
            if let Some(path) = self.resolve(spec.name().as_str(), spec.path()).await? {
                resolved.push(ResolvedShare {
                    spec: spec.clone(),
                    path,
                });
            }
        }
        let tm = if time_machine.enabled() {
            self.resolve(time_machine.name().as_str(), time_machine.path())
                .await?
                .map(|path| ResolvedTimeMachine {
                    time_machine: time_machine.clone(),
                    path,
                })
        } else {
            None
        };
        let text = render_config(&resolved, tm.as_ref());
        let installed = self.inner.service.installed().await;
        if installed {
            self.inner.config.validate(&text).await?;
        }
        Ok(Prepared { text, installed })
    }

    /// Installs a prepared file and asks Samba to reload. Without Samba there
    /// is nothing to do: the database already holds the change, and the file
    /// is written at the next change or start-up once Samba is present.
    pub(super) async fn publish(&self, prepared: Prepared) -> Result<(), DomainError> {
        if !prepared.installed {
            return Ok(());
        }
        if let Err(e) = self.inner.config.install(&prepared.text).await {
            tracing::error!(error = %e, "could not write the Samba include file; it is rewritten on the next change or start");
            return Err(e);
        }
        // A server that is stopped reads the new file when it starts.
        if let Err(e) = self.inner.service.reload().await {
            tracing::warn!(error = %e, "could not make Samba reload its configuration");
        }
        Ok(())
    }

    /// Renders the include file for what the database holds now.
    pub(super) async fn prepare_saved(&self) -> Result<Prepared, DomainError> {
        let store = self.store();
        let specs: Vec<ShareSpec> = store.list().await?.into_iter().map(|s| s.spec).collect();
        let time_machine = store.time_machine().await?;
        self.prepare(&specs, &time_machine).await
    }

    /// True when Samba is installed and `smb.conf` does not load LarOS's file
    /// yet. A `smb.conf` that cannot be read counts as needing it, so the
    /// setup that follows reports the real problem.
    pub(super) async fn needs_include(&self) -> bool {
        self.inner.service.installed().await && !self.inner.config.is_included().await.unwrap_or(false)
    }

    /// Writes the prepared include file, adds its `include =` line to
    /// `smb.conf` when missing, and makes Samba load the result: a reload, or
    /// a restart when the server cannot be reached. Hold the lock. Without
    /// Samba this is `Unavailable`.
    pub(super) async fn set_up_include(&self, prepared: Prepared) -> Result<SambaSetup, DomainError> {
        if !prepared.installed {
            return Err(DomainError::Unavailable("samba"));
        }
        // Our file goes first, so Samba's check of smb.conf sees what it will include.
        self.inner.config.install(&prepared.text).await?;
        let change = self.inner.config.add_include().await?;
        let changed = change == IncludeChange::Added;
        if changed {
            tracing::info!(
                include = self.config_path(),
                "added LarOS's include line to smb.conf"
            );
        }
        let service = &self.inner.service;
        let reloaded = match service.reload().await {
            Ok(()) => true,
            Err(reload) => match service.restart().await {
                Ok(()) => true,
                Err(restart) => {
                    tracing::warn!(%reload, %restart, "Samba could neither reload nor restart");
                    false
                }
            },
        };
        Ok(SambaSetup { changed, reloaded })
    }

    /// Samba's state on this machine.
    pub(super) async fn status(&self) -> SambaStatus {
        let service = &self.inner.service;
        if !service.installed().await {
            return SambaStatus::default();
        }
        let needs_include = match self.inner.config.is_included().await {
            Ok(included) => !included,
            Err(e) => {
                tracing::warn!(error = %e, "could not read smb.conf");
                true
            }
        };
        SambaStatus {
            installed: true,
            running: service.running().await,
            needs_include,
        }
    }

    /// Where LarOS's include file lives.
    pub(super) fn config_path(&self) -> &str {
        self.inner.config.path()
    }

    async fn resolve(&self, name: &str, path: &RelativePath) -> Result<Option<ConfigValue>, DomainError> {
        let absolute = match self.inner.folders.resolve(path).await {
            Ok(absolute) => absolute,
            Err(DomainError::NotFound(_) | DomainError::Forbidden | DomainError::Invalid(_)) => {
                tracing::warn!(share = name, path = %path, "shared folder is missing or outside the files root; share left out");
                return Ok(None);
            }
            Err(e) => return Err(e),
        };
        match ConfigValue::parse(&absolute) {
            Ok(value) => Ok(Some(value)),
            Err(_) => {
                tracing::warn!(
                    share = name,
                    "shared folder's location cannot be written into smb.conf; share left out"
                );
                Ok(None)
            }
        }
    }
}
