//! Reads an app's settings, with the folders, services and ports of its file
//! so the user can pick what to change.

use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppSettings, ServiceDefaults, ServicePort};
use lar_domain::store::LocalizedText;

use super::AppsRuntime;
use super::update_app::current_file;

/// An app's settings and what they can refer to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppSettingsView {
    /// The saved settings, or the defaults.
    pub settings: AppSettings,
    /// Host folders the app's original file mounts.
    pub binds: Vec<String>,
    /// Service names of the original file, the targets of added entries.
    pub services: Vec<String>,
    /// Read-only Compose settings before any overrides.
    pub file_services: Vec<ServiceDefaults>,
    /// Host ports the original file publishes, before the user's changes.
    pub file_ports: Vec<ServicePort>,
    /// The catalog's install notes kept with the app; empty when none.
    pub notes: LocalizedText,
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
        let record = super::require(self.rt.repo.as_ref(), id).await?;
        let file = current_file(&self.rt, id).await?;
        let binds = file.bind_sources();
        let mut settings = self.rt.settings.get(id).await?;
        if record.selection_endpoint().is_some() {
            let private = file.managed_fields();
            settings
                .overrides
                .env
                .retain(|e| !private.contains(&(e.service.clone(), e.name.clone())));
        }
        Ok(AppSettingsView {
            settings,
            file_services: file.service_defaults(&binds),
            binds,
            services: file.services().map(|(name, _)| name.to_owned()).collect(),
            file_ports: file.published_ports(),
            notes: record.notes,
        })
    }
}
