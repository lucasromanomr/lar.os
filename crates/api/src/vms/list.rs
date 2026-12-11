use axum::Json;
use axum::extract::State;
use lar_application::vms::VmsOverview;
use lar_domain::vms::{CreationStage, Vm, VmCreation, VmState, VmSupport};
use serde::Serialize;
use ts_rs::TS;

use super::VmsState;
use crate::error::ApiError;

/// Body of `GET /api/v1/vms`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VmsDto {
    pub support: VmSupportDto,
    /// Empty while the host is not ready.
    pub machines: Vec<VmDto>,
    /// Machines being made, and failed attempts until dismissed.
    pub creating: Vec<VmCreationDto>,
}

/// A machine on its way, or one that could not be made.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VmCreationDto {
    pub name: String,
    pub stage: VmCreationStageDto,
    /// Download progress, when the size is known.
    pub percent: Option<u8>,
    /// Why it failed (`vm_image_download_failed`...), for the `failed` stage.
    pub error_code: Option<String>,
}

/// Where the making of a machine is.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VmCreationStageDto {
    Downloading,
    Unpacking,
    PreparingDisk,
    Starting,
    Failed,
}

impl From<VmCreation> for VmCreationDto {
    fn from(c: VmCreation) -> Self {
        use VmCreationStageDto as S;
        let (stage, percent, error_code) = match c.stage {
            CreationStage::Downloading { percent } => (S::Downloading, percent, None),
            CreationStage::Unpacking => (S::Unpacking, None, None),
            CreationStage::PreparingDisk => (S::PreparingDisk, None, None),
            CreationStage::Starting => (S::Starting, None, None),
            CreationStage::Failed { code } => (S::Failed, None, Some(code.to_owned())),
        };
        Self {
            name: c.name.to_string(),
            stage,
            percent,
            error_code,
        }
    }
}

/// Whether this host can run machines, and what is missing if not.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VmSupportDto {
    pub ready: bool,
    /// `x86_64`, `aarch64` or the unsupported name.
    pub arch: String,
    /// Codes such as `vms_libvirt_missing`, in the order to fix them.
    pub problems: Vec<String>,
    pub cpus: u32,
    #[ts(type = "number")]
    pub memory_mib: u64,
    /// The wired interface machines on the home network use; `null` on Wi-Fi.
    pub home_interface: Option<String>,
}

/// What a machine is doing now.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VmStateDto {
    Running,
    Paused,
    ShutOff,
    Crashed,
    Busy,
}

/// One machine in the list.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct VmDto {
    pub name: String,
    pub uuid: String,
    pub state: VmStateDto,
    pub vcpus: u32,
    #[ts(type = "number")]
    pub memory_mib: u64,
    pub autostart: bool,
}

impl From<VmSupport> for VmSupportDto {
    fn from(s: VmSupport) -> Self {
        Self {
            ready: s.ready(),
            arch: s.arch.name().to_owned(),
            problems: s.problems.iter().map(|p| p.code().to_owned()).collect(),
            cpus: s.cpus,
            memory_mib: s.memory_mib,
            home_interface: s.home_interface,
        }
    }
}

impl From<VmState> for VmStateDto {
    fn from(s: VmState) -> Self {
        match s {
            VmState::Running => Self::Running,
            VmState::Paused => Self::Paused,
            VmState::ShutOff => Self::ShutOff,
            VmState::Crashed => Self::Crashed,
            VmState::Busy => Self::Busy,
        }
    }
}

impl From<Vm> for VmDto {
    fn from(vm: Vm) -> Self {
        Self {
            name: vm.name.to_string(),
            uuid: vm.uuid,
            state: vm.state.into(),
            vcpus: vm.vcpus,
            memory_mib: vm.memory_mib,
            autostart: vm.autostart,
        }
    }
}

impl From<VmsOverview> for VmsDto {
    fn from(o: VmsOverview) -> Self {
        Self {
            support: o.support.into(),
            machines: o.machines.into_iter().map(VmDto::from).collect(),
            creating: o.creating.into_iter().map(VmCreationDto::from).collect(),
        }
    }
}

/// `GET /api/v1/vms`.
pub async fn handle(State(state): State<VmsState>) -> Result<Json<VmsDto>, ApiError> {
    Ok(Json(state.get.execute().await?.into()))
}
