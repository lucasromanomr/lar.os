//! What the user changed about an installed app, kept apart from its Compose
//! file so updates can start from the original and apply these again.

use async_trait::async_trait;

use super::{AppId, AppOverrides, GpuMode, ImagePolicy};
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
    /// Name shown instead of the app's own; never restarts anything.
    pub display_name: Option<String>,
    /// Icon shown instead of the app's own; never restarts anything.
    pub icon_url: Option<String>,
    /// The app's page opens in a LarOS window instead of a browser tab; never restarts anything.
    pub open_in_window: bool,
    /// Ports, variables, folders and labels added to the app's services.
    pub overrides: AppOverrides,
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
            .ok_or_else(|| {
                DomainError::invalid(
                    "app_restart_policy_unknown",
                    format!("{raw} is not a restart policy"),
                )
                .with("policy", raw)
            })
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
            let (min, max) = (Self::MIN_MEMORY_MIB, Self::MAX_MEMORY_MIB);
            let message = format!("the memory limit must be between {min} MiB and {max} MiB");
            return Err(DomainError::invalid("app_memory_limit_range", message)
                .with("min", min)
                .with("max", max));
        }
        if let Some(path) = self.read_only.iter().find(|p| !binds.contains(p)) {
            let message = format!("{path} is not a folder this app mounts");
            return Err(DomainError::invalid("app_folder_not_mounted", message).with("path", path));
        }
        if let Some(name) = &self.display_name
            && (name.trim() != name
                || name.is_empty()
                || name.chars().count() > 64
                || name.chars().any(char::is_control))
        {
            return Err(name_length());
        }
        if let Some(icon) = &self.icon_url
            && !is_icon_url(icon)
        {
            return Err(DomainError::invalid(
                "app_icon_invalid",
                "the icon must be an http(s) link or a path starting with /",
            ));
        }
        Ok(())
    }

    /// Whether `other` runs the same containers: only the fields that never
    /// restart anything (auto update, name, icon, opening in a window) differ.
    pub fn same_containers(&self, other: &Self) -> bool {
        let plain = |s: &Self| Self {
            auto_update: false,
            display_name: None,
            icon_url: None,
            open_in_window: false,
            ..s.clone()
        };
        plain(self) == plain(other)
    }
}

/// `http(s)://…` or a server path such as `/icons/x.png`, at most 2048 bytes.
fn is_icon_url(icon: &str) -> bool {
    let shape = icon.starts_with("https://")
        || icon.starts_with("http://")
        || (icon.starts_with('/') && !icon.starts_with("//"));
    shape && icon.len() <= 2048 && !icon.chars().any(|c| c.is_whitespace() || c.is_control())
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

/// Display names are 1 to 64 characters, for store and custom apps alike.
pub(crate) fn name_length() -> DomainError {
    DomainError::invalid("app_name_length", "the name must have 1 to 64 characters").with("max", 64)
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
        let named = AppSettings {
            display_name: Some("My media".into()),
            icon_url: Some("/icons/media.png".into()),
            open_in_window: true,
            ..AppSettings::default()
        };
        assert!(named.check(&[]).is_ok());
        assert!(named.same_containers(&AppSettings::default()));
        assert!(!ok.same_containers(&AppSettings::default()));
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
            AppSettings {
                display_name: Some(" padded ".into()),
                ..AppSettings::default()
            },
            AppSettings {
                display_name: Some("x".repeat(65)),
                ..AppSettings::default()
            },
            AppSettings {
                icon_url: Some("javascript:alert(1)".into()),
                ..AppSettings::default()
            },
            AppSettings {
                icon_url: Some("//evil.example/x.png".into()),
                ..AppSettings::default()
            },
        ] {
            assert!(
                matches!(bad.check(&binds), Err(DomainError::Rule { .. })),
                "{bad:?}"
            );
        }
    }
}
