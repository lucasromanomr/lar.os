mod include;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError};

use futures_util::lock::{Mutex, MutexGuard};
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::shares::{
    ConfigValue, ResolvedShare, ResolvedTimeMachine, SambaConfig, SambaService, SambaStatus, ShareFolders,
    ShareSpec, ShareStore, TimeMachine, changed_sections, render_config,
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
    /// The last file installed, to tell which shares a new one changes.
    /// Only touched under `lock`, and never held across an await.
    last: std::sync::Mutex<Option<String>>,
    /// The database moved on but the file could not be written: the next
    /// change first rewrites the file from the database.
    stale: AtomicBool,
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
                last: std::sync::Mutex::new(None),
                stale: AtomicBool::new(false),
            }),
        }
    }

    /// Waits for any other change to finish. Hold the guard for the whole change.
    /// If an earlier change saved to the database but could not write the file,
    /// the file is first rewritten from the database, so a retried request (a
    /// DELETE that now answers 404) cannot leave the old share served.
    pub(super) async fn lock(&self) -> MutexGuard<'_, ()> {
        let guard = self.inner.lock.lock().await;
        if self.inner.stale.load(Ordering::SeqCst)
            && let Err(e) = self.publish_saved().await
        {
            tracing::warn!(error = %e, "could not rewrite the Samba include file from the database");
        }
        guard
    }

    /// Renders and installs the file for what the database holds. Call with the lock held.
    pub(super) async fn publish_saved(&self) -> Result<(), DomainError> {
        let prepared = self.prepare_saved().await?;
        self.publish(prepared).await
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

    /// The Time Machine folder must exist and, after following links, must not
    /// be the files root itself (a `TimeMachine -> .` link would share it all).
    pub(super) async fn check_time_machine_folder(&self, path: &RelativePath) -> Result<(), DomainError> {
        self.check_folder(path).await?;
        if self.is_files_root(path).await? {
            return Err(DomainError::Invalid(
                "Time Machine needs its own folder, not the whole files root".into(),
            ));
        }
        Ok(())
    }

    async fn is_files_root(&self, path: &RelativePath) -> Result<bool, DomainError> {
        let folders = &self.inner.folders;
        Ok(folders.resolve(path).await? == folders.resolve(&RelativePath::root()).await?)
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
            let path = self
                .resolve(time_machine.name().as_str(), time_machine.path())
                .await?;
            if path.is_some() && self.is_files_root(time_machine.path()).await? {
                tracing::warn!("Time Machine folder leads to the whole files root; left out");
                None
            } else {
                path.map(|path| ResolvedTimeMachine {
                    time_machine: time_machine.clone(),
                    path,
                })
            }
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
        let previous = self.install(&prepared.text).await?;
        // A server that is stopped reads the new file when it starts.
        if let Err(e) = self.inner.service.reload().await {
            tracing::warn!(error = %e, "could not make Samba reload its configuration");
        }
        self.close_changed(previous, &prepared.text).await;
        Ok(())
    }

    /// Writes the include file. On failure the next change first rewrites it
    /// from the database; on success, returns the file it replaced.
    async fn install(&self, text: &str) -> Result<Option<String>, DomainError> {
        if let Err(e) = self.inner.config.install(text).await {
            tracing::error!(error = %e, "could not write the Samba include file; it is rewritten on the next change or start");
            self.inner.stale.store(true, Ordering::SeqCst);
            return Err(e);
        }
        self.inner.stale.store(false, Ordering::SeqCst);
        let mut last = self.inner.last.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(last.replace(text.to_owned()))
    }

    /// Open connections keep the rules they started with: end them on every
    /// share that is gone or changed since `previous`, so revoked access stops now.
    async fn close_changed(&self, previous: Option<String>, text: &str) {
        for name in previous
            .map(|old| changed_sections(&old, text))
            .unwrap_or_default()
        {
            if let Err(e) = self.inner.service.close_share(&name).await {
                tracing::warn!(error = %e, share = %name, "could not close connections to a changed share");
            }
        }
    }

    /// Renders the include file for what the database holds now.
    pub(super) async fn prepare_saved(&self) -> Result<Prepared, DomainError> {
        let store = self.store();
        let specs: Vec<ShareSpec> = store.list().await?.into_iter().map(|s| s.spec).collect();
        let time_machine = store.time_machine().await?;
        self.prepare(&specs, &time_machine).await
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
