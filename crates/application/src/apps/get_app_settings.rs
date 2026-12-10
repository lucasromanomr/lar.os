//! Reads an app's settings, with the folders it mounts so the user can pick
//! which of them are read only.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppSettings};

use super::AppsRuntime;
use super::update_app::current_file;

/// An app's settings and what they can refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettingsView {
    /// The saved settings, or the defaults.
    pub settings: AppSettings,
    /// Host folders the app's original file mounts.
    pub binds: Vec<String>,
}

/// Use case: an app's settings.
#[derive(Clone, Debug)]
pub struct GetAppSettings {
    rt: AppsRuntime,
}

impl GetAppSettings {
    /// Builds the use case.
    pub fn new(rt: AppsRuntime) -> Self {
        Self { rt }
    }

    /// `NotFound` when the app is not installed.
    pub async fn execute(&self, id: &AppId) -> Result<AppSettingsView, DomainError> {
        super::require(self.rt.repo.as_ref(), id).await?;
        let binds = current_file(&self.rt, id).await?.bind_sources();
        Ok(AppSettingsView {
            settings: self.rt.settings.get(id).await?,
            binds,
        })
    }
}
