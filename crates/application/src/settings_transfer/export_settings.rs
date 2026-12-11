//! Use case: the settings as one password-protected file.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::settings_transfer::{SettingsSealer, SettingsSnapshot, TransferPassword};

/// Use case: copy the settings and seal them with the password the user chose for the file.
#[derive(Clone)]
pub struct ExportSettings {
    snapshot: Arc<dyn SettingsSnapshot>,
    sealer: Arc<dyn SettingsSealer>,
}

impl std::fmt::Debug for ExportSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ExportSettings").finish_non_exhaustive()
    }
}

impl ExportSettings {
    pub fn new(snapshot: Arc<dyn SettingsSnapshot>, sealer: Arc<dyn SettingsSealer>) -> Self {
        Self { snapshot, sealer }
    }

    pub async fn execute(&self, password: &str) -> Result<Vec<u8>, DomainError> {
        let password = TransferPassword::parse(password)?;
        let plain = self.snapshot.export().await?;
        self.sealer.seal(plain, &password).await
    }
}
