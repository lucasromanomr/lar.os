use std::fmt;
use std::str::FromStr;

use crate::DomainError;

/// Docker's id or name of a container. Checked so it cannot change the API path it is put in.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ContainerId(String);

impl ContainerId {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        let valid_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
        let starts_ok = raw.starts_with(|c: char| c.is_ascii_alphanumeric());
        if !starts_ok || raw.len() > 128 || !raw.chars().all(valid_char) {
            return Err(DomainError::Invalid(format!("\"{raw}\" is not a container id")));
        }
        Ok(Self(raw.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for ContainerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// A container as Docker reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    pub id: ContainerId,
    pub name: String,
    pub image: String,
    pub state: ContainerState,
    /// Docker's own words, such as "Up 2 hours".
    pub status: String,
    /// Compose project label, when the container belongs to one.
    pub project: Option<String>,
    /// Compose service label, when the container belongs to one.
    pub service: Option<String>,
    pub ports: Vec<PortBinding>,
    /// Unix seconds UTC.
    pub created: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerState {
    Created,
    Running,
    Paused,
    Restarting,
    Exited,
    Dead,
    Other,
}

impl ContainerState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Created => "created",
            Self::Running => "running",
            Self::Paused => "paused",
            Self::Restarting => "restarting",
            Self::Exited => "exited",
            Self::Dead => "dead",
            Self::Other => "other",
        }
    }
}

/// A container port reachable from the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortBinding {
    pub host_port: u16,
    pub container_port: u16,
    pub protocol: crate::store::PortProtocol,
}

/// Live usage of one running container.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct ContainerStats {
    /// Share of the whole machine since the previous sample, 0 to 100.
    pub cpu_percent: f32,
    /// Memory in use, page cache excluded.
    pub memory_bytes: u64,
}

/// What a user can do to a running or stopped container.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContainerAction {
    Start,
    Stop,
    Restart,
}

impl FromStr for ContainerAction {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "start" => Ok(Self::Start),
            "stop" => Ok(Self::Stop),
            "restart" => Ok(Self::Restart),
            _ => Err(DomainError::Invalid(format!(
                "action must be start, stop or restart, got \"{s}\""
            ))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn container_ids_cannot_escape_the_path() {
        assert!(ContainerId::parse("3f2a9c").is_ok());
        assert!(ContainerId::parse("immich-server").is_ok());
        for bad in ["", "../x", "a/b", ".x", "a?b", "a b"] {
            assert!(ContainerId::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn parses_actions() {
        assert_eq!(
            "restart".parse::<ContainerAction>().unwrap(),
            ContainerAction::Restart
        );
        assert!("kill".parse::<ContainerAction>().is_err());
    }
}
