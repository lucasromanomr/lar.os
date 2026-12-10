//! The fake machine's settings store, Docker networks and GPU.

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, AppNetworks, AppSettings, AppSettingsRepository, GpuDevices, GpuProbe};

use super::fakes_world::World;

impl World {
    /// Saves settings for `id` as if the user had changed them earlier.
    pub fn set_settings(&self, id: &str, settings: AppSettings) {
        self.with(|m| m.settings.insert(id.into(), settings));
    }

    /// The networks created so far.
    pub fn networks(&self) -> Vec<String> {
        self.with(|m| m.networks.clone())
    }
}

#[async_trait]
impl AppSettingsRepository for World {
    async fn get(&self, id: &AppId) -> Result<AppSettings, DomainError> {
        Ok(self.with(|m| m.settings.get(id.as_str()).cloned().unwrap_or_default()))
    }
    async fn save(&self, id: &AppId, settings: &AppSettings) -> Result<(), DomainError> {
        self.call(format!("save-settings {id}"));
        self.with(|m| m.settings.insert(id.to_string(), settings.clone()));
        Ok(())
    }
    async fn delete(&self, id: &AppId) -> Result<(), DomainError> {
        self.with(|m| m.settings.remove(id.as_str()));
        Ok(())
    }
}

#[async_trait]
impl AppNetworks for World {
    async fn ensure_network(&self, name: &str) -> Result<(), DomainError> {
        self.with(|m| {
            if !m.networks.iter().any(|n| n == name) {
                m.networks.push(name.into());
            }
        });
        Ok(())
    }
}

/// A server with one render node owned by group 993.
#[async_trait]
impl GpuProbe for World {
    async fn detect(&self) -> Result<GpuDevices, DomainError> {
        Ok(GpuDevices {
            render_nodes: vec!["/dev/dri/renderD128".into()],
            groups: vec![993],
            ..GpuDevices::default()
        })
    }
}
