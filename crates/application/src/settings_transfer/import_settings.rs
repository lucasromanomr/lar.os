//! Use case: replace the settings with the ones in an exported file, then restart.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use lar_domain::DomainError;
use lar_domain::factory_reset::ServerRestart;
use lar_domain::settings_transfer::{ImportReport, MAX_FILE_BYTES, SettingsSealer, SettingsSnapshot};

/// Use case: open the file with its password, take its settings in and restart LarOS so every
/// feature reads them afresh.
#[derive(Clone)]
pub struct ImportSettings {
    snapshot: Arc<dyn SettingsSnapshot>,
    sealer: Arc<dyn SettingsSealer>,
    restart: Arc<dyn ServerRestart>,
    /// Set once an import succeeded: the server is about to restart.
    done: Arc<AtomicBool>,
}

impl std::fmt::Debug for ImportSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ImportSettings").finish_non_exhaustive()
    }
}

impl ImportSettings {
    pub fn new(
        snapshot: Arc<dyn SettingsSnapshot>,
        sealer: Arc<dyn SettingsSealer>,
        restart: Arc<dyn ServerRestart>,
    ) -> Self {
        Self {
            snapshot,
            sealer,
            restart,
            done: Arc::default(),
        }
    }

    /// Takes the settings in. The caller answers, then calls [`Self::restart`].
    pub async fn execute(&self, file: Vec<u8>, password: &str) -> Result<ImportReport, DomainError> {
        if file.len() > MAX_FILE_BYTES {
            return Err(DomainError::invalid(
                "settings_transfer_not_a_file",
                "the file is too large",
            ));
        }
        if self.done.load(Ordering::Acquire) {
            return Err(DomainError::conflict(
                "settings_transfer_restarting",
                "LarOS is restarting",
            ));
        }
        let plain = self.sealer.open(file, password).await?;
        let report = self.snapshot.import(plain).await?;
        self.done.store(true, Ordering::Release);
        Ok(report)
    }

    /// Restarts LarOS after a successful import; does nothing otherwise.
    pub fn restart(&self) {
        if self.done.load(Ordering::Acquire) {
            self.restart.restart();
        }
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use std::sync::Mutex;
    use std::sync::atomic::AtomicUsize;

    use async_trait::async_trait;
    use lar_domain::settings_transfer::TransferPassword;

    use super::super::ExportSettings;
    use super::*;

    /// Seals by prefixing the password; a store that keeps one copy.
    #[derive(Default)]
    struct Fake {
        settings: Mutex<Vec<u8>>,
        restarts: AtomicUsize,
    }

    #[async_trait]
    impl SettingsSealer for Fake {
        async fn seal(&self, plain: Vec<u8>, p: &TransferPassword) -> Result<Vec<u8>, DomainError> {
            Ok([p.expose().as_bytes(), b"|", &plain].concat())
        }
        async fn open(&self, sealed: Vec<u8>, p: &str) -> Result<Vec<u8>, DomainError> {
            let prefix = format!("{p}|");
            sealed
                .strip_prefix(prefix.as_bytes())
                .map(<[u8]>::to_vec)
                .ok_or(DomainError::invalid("settings_transfer_wrong_password", "wrong"))
        }
    }

    #[async_trait]
    impl SettingsSnapshot for Fake {
        async fn export(&self) -> Result<Vec<u8>, DomainError> {
            Ok(self.settings.lock().unwrap().clone())
        }
        async fn import(&self, plain: Vec<u8>) -> Result<ImportReport, DomainError> {
            *self.settings.lock().unwrap() = plain;
            Ok(ImportReport { tables: 3 })
        }
    }

    impl ServerRestart for Fake {
        fn restart(&self) {
            self.restarts.fetch_add(1, Ordering::SeqCst);
        }
    }

    #[tokio::test]
    async fn round_trip_then_one_restart() {
        let fake = Arc::new(Fake::default());
        *fake.settings.lock().unwrap() = b"settings".to_vec();
        let export = ExportSettings::new(fake.clone(), fake.clone());
        assert_eq!(
            export.execute("short").await.unwrap_err().code(),
            Some("settings_transfer_password_short")
        );
        let file = export.execute("a good password").await.unwrap();

        let import = ImportSettings::new(fake.clone(), fake.clone(), fake.clone());
        import.restart();
        assert_eq!(fake.restarts.load(Ordering::SeqCst), 0);
        let err = import.execute(file.clone(), "wrong password").await.unwrap_err();
        assert_eq!(err.code(), Some("settings_transfer_wrong_password"));
        *fake.settings.lock().unwrap() = Vec::new();
        assert_eq!(
            import
                .execute(file.clone(), "a good password")
                .await
                .unwrap()
                .tables,
            3
        );
        assert_eq!(*fake.settings.lock().unwrap(), b"settings");
        assert_eq!(
            import.execute(file, "a good password").await.unwrap_err().code(),
            Some("settings_transfer_restarting")
        );
        import.restart();
        assert_eq!(fake.restarts.load(Ordering::SeqCst), 1);
    }
}
