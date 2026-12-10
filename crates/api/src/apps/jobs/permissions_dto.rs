//! The powers an app asks for, as the UI shows them and sends back once the
//! user approved them.

use lar_domain::apps::Permissions;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Powers an app asks for beyond an ordinary isolated container. Install and
/// update requests carry it back as `approved`: what the user saw and allowed.
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PermissionsDto {
    pub host_network: bool,
    pub privileged: bool,
    pub host_processes: bool,
    pub docker_socket: bool,
    pub devices: Vec<String>,
    pub capabilities: Vec<String>,
    pub shared_folders: Vec<String>,
    pub system_paths: Vec<String>,
    /// Kernel guards switched off (`seccomp:unconfined`...).
    pub security_options: Vec<String>,
    /// Any of the above that gives the app power over the whole server; it
    /// must be approved before installing. Ignored when sent back.
    pub elevated: bool,
}

impl From<Permissions> for PermissionsDto {
    fn from(p: Permissions) -> Self {
        Self {
            elevated: p.is_elevated(),
            host_network: p.host_network,
            privileged: p.privileged,
            host_processes: p.host_processes,
            docker_socket: p.docker_socket,
            devices: p.devices,
            capabilities: p.capabilities,
            shared_folders: p.shared_folders,
            system_paths: p.system_paths,
            security_options: p.security_options,
        }
    }
}

impl From<PermissionsDto> for Permissions {
    fn from(p: PermissionsDto) -> Self {
        Self {
            host_network: p.host_network,
            privileged: p.privileged,
            host_processes: p.host_processes,
            docker_socket: p.docker_socket,
            devices: p.devices,
            capabilities: p.capabilities,
            shared_folders: p.shared_folders,
            system_paths: p.system_paths,
            security_options: p.security_options,
        }
    }
}
