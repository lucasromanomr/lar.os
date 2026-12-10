use axum::Json;
use axum::extract::State;
use lar_domain::system::{CpuUsage, DiskUsage, MemoryUsage, NetworkRate, SystemMetrics};
use serde::Serialize;
use ts_rs::TS;

use super::SystemState;
use crate::error::ApiError;

/// Wire format of `GET /api/v1/system/metrics` and of each `metrics` event on the stream.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SystemMetricsDto {
    pub cpu: CpuDto,
    pub memory: MemoryDto,
    pub disks: Vec<DiskDto>,
    pub network: Vec<NetworkDto>,
    pub temperature_celsius: Option<f32>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CpuDto {
    pub total_percent: f32,
    pub per_core_percent: Vec<f32>,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemoryDto {
    #[ts(type = "number")]
    pub total_bytes: u64,
    #[ts(type = "number")]
    pub used_bytes: u64,
    #[ts(type = "number")]
    pub swap_total_bytes: u64,
    #[ts(type = "number")]
    pub swap_used_bytes: u64,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskDto {
    pub mount_point: String,
    pub device: String,
    pub fs_type: String,
    #[ts(type = "number")]
    pub total_bytes: u64,
    #[ts(type = "number")]
    pub used_bytes: u64,
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NetworkDto {
    pub interface: String,
    #[ts(type = "number")]
    pub rx_bytes_per_sec: u64,
    #[ts(type = "number")]
    pub tx_bytes_per_sec: u64,
}

impl From<SystemMetrics> for SystemMetricsDto {
    fn from(m: SystemMetrics) -> Self {
        Self {
            cpu: m.cpu.into(),
            memory: m.memory.into(),
            disks: m.disks.into_iter().map(Into::into).collect(),
            network: m.network.into_iter().map(Into::into).collect(),
            temperature_celsius: m.temperature_celsius,
        }
    }
}

impl From<CpuUsage> for CpuDto {
    fn from(c: CpuUsage) -> Self {
        Self {
            total_percent: c.total_percent,
            per_core_percent: c.per_core_percent,
        }
    }
}

impl From<MemoryUsage> for MemoryDto {
    fn from(m: MemoryUsage) -> Self {
        Self {
            total_bytes: m.total_bytes,
            used_bytes: m.used_bytes,
            swap_total_bytes: m.swap_total_bytes,
            swap_used_bytes: m.swap_used_bytes,
        }
    }
}

impl From<DiskUsage> for DiskDto {
    fn from(d: DiskUsage) -> Self {
        Self {
            mount_point: d.mount_point,
            device: d.device,
            fs_type: d.fs_type,
            total_bytes: d.total_bytes,
            used_bytes: d.used_bytes,
        }
    }
}

impl From<NetworkRate> for NetworkDto {
    fn from(n: NetworkRate) -> Self {
        Self {
            interface: n.interface,
            rx_bytes_per_sec: n.rx_bytes_per_sec,
            tx_bytes_per_sec: n.tx_bytes_per_sec,
        }
    }
}

pub async fn handle(State(state): State<SystemState>) -> Result<Json<SystemMetricsDto>, ApiError> {
    Ok(Json(state.get_metrics.execute().await?.into()))
}
