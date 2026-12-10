use axum::Json;
use axum::extract::State;
use lar_application::disks::{DiskListing, ListedDisk};
use lar_domain::disks::{Partition, Transport};
use serde::Serialize;
use ts_rs::TS;

use super::{DiskHealthDto, DisksState, rfc3339};
use crate::error::ApiError;

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum TransportDto {
    Nvme,
    Sata,
    Usb,
    Sd,
    Other,
}

impl From<Transport> for TransportDto {
    fn from(t: Transport) -> Self {
        match t {
            Transport::Nvme => Self::Nvme,
            Transport::Sata => Self::Sata,
            Transport::Usb => Self::Usb,
            Transport::Sd => Self::Sd,
            Transport::Other => Self::Other,
        }
    }
}

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PartitionDto {
    pub name: String,
    pub fs_type: Option<String>,
    pub label: Option<String>,
    pub uuid: Option<String>,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub mount_point: Option<String>,
    /// Filesystem size and use, only while mounted.
    #[ts(type = "number | null")]
    pub total_bytes: Option<u64>,
    #[ts(type = "number | null")]
    pub used_bytes: Option<u64>,
}

impl From<Partition> for PartitionDto {
    fn from(p: Partition) -> Self {
        Self {
            name: p.name.to_string(),
            fs_type: p.fs_type,
            label: p.label,
            uuid: p.uuid,
            size_bytes: p.size_bytes,
            mount_point: p.mount_point.map(|m| m.to_string_lossy().into_owned()),
            total_bytes: p.total_bytes,
            used_bytes: p.used_bytes,
        }
    }
}

/// A physical drive (named apart from the monitor's mounted-filesystem `DiskDto`).
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PhysicalDiskDto {
    pub name: String,
    pub model: Option<String>,
    pub serial: Option<String>,
    #[ts(type = "number")]
    pub size_bytes: u64,
    pub transport: TransportDto,
    pub rotational: bool,
    pub removable: bool,
    /// Holds `/`, the LarOS's data or the files root; never mountable from the UI.
    pub system: bool,
    pub partitions: Vec<PartitionDto>,
    /// `null` until the background monitor has read this disk.
    pub health: Option<DiskHealthDto>,
}

impl From<ListedDisk> for PhysicalDiskDto {
    fn from(l: ListedDisk) -> Self {
        let d = l.disk;
        Self {
            name: d.name.to_string(),
            model: d.model,
            serial: d.serial,
            size_bytes: d.size_bytes,
            transport: d.transport.into(),
            rotational: d.rotational,
            removable: d.removable,
            system: l.system,
            partitions: d.partitions.into_iter().map(Into::into).collect(),
            health: l.health.map(Into::into),
        }
    }
}

/// Wire format of `GET /api/v1/disks`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DiskListDto {
    /// When the monitor last read SMART, RFC 3339 UTC; `null` before the first read.
    pub checked_at: Option<String>,
    pub disks: Vec<PhysicalDiskDto>,
}

impl From<DiskListing> for DiskListDto {
    fn from(l: DiskListing) -> Self {
        Self {
            checked_at: l.checked_at.map(rfc3339),
            disks: l.disks.into_iter().map(Into::into).collect(),
        }
    }
}

pub async fn handle(State(state): State<DisksState>) -> Result<Json<DiskListDto>, ApiError> {
    Ok(Json(state.list.execute().await?.into()))
}
