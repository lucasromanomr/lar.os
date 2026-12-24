//! Ports for the factory reset tests.

use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{ComposeLine, ComposeProject, ComposeRunner};
use lar_domain::factory_reset::{BackupName, OldState, ResetStager, ServerRestart};

/// Records `down` calls; fails for the project named in `fail`.
#[derive(Default)]
pub struct Compose {
    pub downs: Mutex<Vec<String>>,
    pub fail: Option<&'static str>,
}

#[async_trait]
impl ComposeRunner for Compose {
    async fn up(
        &self,
        _: &ComposeProject,
        _: &Path,
        _: &(dyn Fn(ComposeLine) + Send + Sync),
    ) -> Result<(), DomainError> {
        unimplemented!()
    }
    async fn down(
        &self,
        project: &ComposeProject,
        file: Option<&Path>,
        volumes: bool,
    ) -> Result<(), DomainError> {
        assert!(file.is_none() && !volumes, "keeps data and needs no file");
        self.downs.lock().unwrap().push(project.as_str().to_owned());
        if self.fail == Some(project.as_str()) {
            return Err(DomainError::external("docker", "stuck"));
        }
        Ok(())
    }
}

/// Counts stagings; fails when `fail` is set.
#[derive(Default)]
pub struct Stager {
    pub staged: AtomicUsize,
    pub fail: bool,
}

#[async_trait]
impl ResetStager for Stager {
    async fn stage(&self, _: OldState) -> Result<BackupName, DomainError> {
        if self.fail {
            return Err(DomainError::external("disk", "read-only"));
        }
        self.staged.fetch_add(1, Ordering::SeqCst);
        BackupName::parse("factory-reset-test")
    }
}

/// Counts restarts.
#[derive(Default)]
pub struct Restart(pub AtomicUsize);

impl ServerRestart for Restart {
    fn restart(&self) {
        self.0.fetch_add(1, Ordering::SeqCst);
    }
}
