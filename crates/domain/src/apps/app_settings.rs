//! What the user changed about an installed app, kept apart from its Compose
//! file so updates can start from the original and apply these again.

use async_trait::async_trait;

use super::{AppId, GpuMode, ImagePolicy};
use crate::DomainError;

/// Name of the network apps join to reach each other by name.
pub const SHARED_NETWORK: &str = "lar-shared";

/// Per-app settings. The default changes nothing in the app's file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AppSettings {
    /// Install updates found by the daily check, unless they ask for new permissions.
    pub auto_update: bool,
    /// Restart policy for every service; `None` keeps the file's.
    pub restart: Option<RestartPolicy>,
    /// Memory limit for each service, in MiB; `None` keeps the file's.
    pub memory_mib: Option<u32>,
    /// Host folders, among the app's bind mounts, mounted read only.
    pub read_only: Vec<String>,
    /// Which network the app's services use.
    pub network: AppNetwork,
    /// Whether the app gets the server's GPU.
    pub gpu: GpuMode,
    /// Whether the app follows its image tags or runs pinned builds.
    pub image_policy: ImagePolicy,
}

/// When Docker restarts a container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestartPolicy {
    No,
    Always,
    UnlessStopped,
    OnFailure,
}

/// The app's network.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum AppNetwork {
    /// The project's own bridge network, as the file says.
    #[default]
    Default,
    /// The server's network stack (`network_mode: host`); ports are not published.
    Host,
    /// The project network plus [`SHARED_NETWORK`], created on demand.
    Shared,
}

impl RestartPolicy {
    /// The Compose spelling.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::No => "no",
            Self::Always => "always",
            Self::UnlessStopped => "unless-stopped",
            Self::OnFailure => "on-failure",
        }
    }

    /// Reads the Compose spelling.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        [Self::No, Self::Always, Self::UnlessStopped, Self::OnFailure]
            .into_iter()
            .find(|p| p.as_str() == raw)
            .ok_or_else(|| DomainError::Invalid(format!("{raw} is not a restart policy")))
    }
}

impl AppSettings {
    /// Smallest memory limit accepted: below this most apps do not even start.
    pub const MIN_MEMORY_MIB: u32 = 32;
    /// Largest memory limit accepted (1 TiB).
    pub const MAX_MEMORY_MIB: u32 = 1024 * 1024;

    /// Checks the values against the app's bind mounts (`binds`, host paths).
    pub fn check(&self, binds: &[String]) -> Result<(), DomainError> {
        if let Some(mib) = self.memory_mib
            && !(Self::MIN_MEMORY_MIB..=Self::MAX_MEMORY_MIB).contains(&mib)
        {
            return Err(DomainError::Invalid(format!(
                "the memory limit must be between {} MiB and {} MiB",
                Self::MIN_MEMORY_MIB,
                Self::MAX_MEMORY_MIB
            )));
        }
        if let Some(path) = self.read_only.iter().find(|p| !binds.contains(p)) {
            return Err(DomainError::Invalid(format!(
                "{path} is not a folder this app mounts"
            )));
        }
        Ok(())
    }
}

/// Port: stored app settings.
#[async_trait]
pub trait AppSettingsRepository: Send + Sync {
    /// The app's settings; the default when none were saved.
    async fn get(&self, id: &AppId) -> Result<AppSettings, DomainError>;
    /// Inserts or replaces the app's settings.
    async fn save(&self, id: &AppId, settings: &AppSettings) -> Result<(), DomainError>;
    /// Forgets the app's settings.
    async fn delete(&self, id: &AppId) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn restart_policies_round_trip() {
        for p in [
            RestartPolicy::No,
            RestartPolicy::Always,
            RestartPolicy::UnlessStopped,
            RestartPolicy::OnFailure,
        ] {
            assert_eq!(RestartPolicy::parse(p.as_str()).unwrap(), p);
        }
        assert!(RestartPolicy::parse("sometimes").is_err());
    }

    #[test]
    fn checks_memory_and_read_only_folders() {
        let binds = vec!["/DATA/Media".to_owned()];
        let ok = AppSettings {
            memory_mib: Some(512),
            read_only: binds.clone(),
            ..AppSettings::default()
        };
        assert!(ok.check(&binds).is_ok());
        assert!(AppSettings::default().check(&[]).is_ok());
        for bad in [
            AppSettings {
                memory_mib: Some(8),
                ..AppSettings::default()
            },
            AppSettings {
                memory_mib: Some(u32::MAX),
                ..AppSettings::default()
            },
            AppSettings {
                read_only: vec!["/etc".into()],
                ..AppSettings::default()
            },
        ] {
            assert!(
                matches!(bad.check(&binds), Err(DomainError::Invalid(_))),
                "{bad:?}"
            );
        }
    }
}
