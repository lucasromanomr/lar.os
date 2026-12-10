use std::collections::BTreeMap;

use axum::Json;
use axum::extract::{Query, State};
use lar_application::apps::InstallPreview;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, Permissions, PortProtocol};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppJobsState;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlanParams {
    store_id: Option<String>,
}

/// Powers an app asks for beyond an ordinary isolated container.
#[derive(Debug, Serialize, TS)]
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
    /// Any of the above that gives the app power over the whole server.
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
        }
    }
}

/// One published port of the store file and where it would land.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PlannedPortDto {
    pub service: String,
    /// The port as the store file writes it; the key for `ports` overrides.
    pub port: u16,
    /// The port inside the container.
    pub target: u16,
    /// `tcp` or `udp`.
    pub protocol: String,
    /// The host port it would get.
    pub host_port: u16,
    /// Set when `hostPort` is already in use: a free port to use instead.
    pub suggestion: Option<u16>,
    pub in_use: bool,
}

/// What installing a store app would do.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct InstallPreviewDto {
    pub app_id: String,
    pub name: String,
    /// Whether the app runs on this server's processor.
    pub supported: bool,
    pub installed: bool,
    pub permissions: PermissionsDto,
    pub ports: Vec<PlannedPortDto>,
    pub web_port: Option<u16>,
}

impl From<InstallPreview> for InstallPreviewDto {
    fn from(p: InstallPreview) -> Self {
        let ports = p
            .ports
            .iter()
            .map(|sp| {
                let host_port = p.moves.get(&sp.published).copied().unwrap_or(sp.published);
                let conflict = p.conflicts.iter().find(|c| c.port == host_port);
                PlannedPortDto {
                    service: sp.service.clone(),
                    port: sp.published,
                    target: sp.target,
                    protocol: match sp.protocol {
                        PortProtocol::Tcp => "tcp".into(),
                        PortProtocol::Udp => "udp".into(),
                    },
                    host_port,
                    suggestion: conflict.and_then(|c| c.suggestion),
                    in_use: conflict.is_some(),
                }
            })
            .collect();
        Self {
            app_id: p.app_id.to_string(),
            name: p.name,
            supported: p.supported,
            installed: p.installed,
            permissions: p.permissions.into(),
            ports,
            web_port: p.web_port,
        }
    }
}

/// `GET /api/v1/apps/plan?storeId=jellyfin`: permissions, ports and
/// compatibility of a store app, before installing it.
pub async fn handle(
    State(state): State<AppJobsState>,
    Query(p): Query<PlanParams>,
) -> Result<Json<InstallPreviewDto>, ApiError> {
    let raw = p
        .store_id
        .ok_or_else(|| DomainError::Invalid("storeId is required".into()))?;
    let id = AppId::parse(&raw)?;
    let preview = state.plan.execute(&id, &BTreeMap::new()).await?;
    Ok(Json(preview.into()))
}
