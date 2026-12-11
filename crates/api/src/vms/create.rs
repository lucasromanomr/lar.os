use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::vms::{ReadyImage, VmName, VmNetwork, VmSource, VmSpec};
use serde::Deserialize;
use ts_rs::TS;

use super::VmsState;
use crate::error::ApiError;

/// A ready image the app offers.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ReadyImageDto {
    HomeAssistant,
}

/// What the machine boots from.
#[derive(Debug, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum VmSourceDto {
    /// An ISO in Files, by its path relative to the files root.
    Iso {
        path: String,
    },
    Image {
        image: ReadyImageDto,
    },
}

/// How the machine reaches the network.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum VmNetworkDto {
    Home,
    Private,
}

/// Body of `POST /api/v1/vms`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CreateVmDto {
    pub name: String,
    pub vcpus: u32,
    #[ts(type = "number")]
    pub memory_mib: u64,
    pub disk_gib: u32,
    pub source: VmSourceDto,
    pub network: VmNetworkDto,
}

impl TryFrom<CreateVmDto> for VmSpec {
    type Error = DomainError;

    fn try_from(dto: CreateVmDto) -> Result<Self, DomainError> {
        Ok(Self {
            name: VmName::parse(dto.name.trim())?,
            vcpus: dto.vcpus,
            memory_mib: dto.memory_mib,
            disk_gib: dto.disk_gib,
            source: match dto.source {
                VmSourceDto::Iso { path } => VmSource::Iso(RelativePath::parse(&path)?),
                VmSourceDto::Image {
                    image: ReadyImageDto::HomeAssistant,
                } => VmSource::Image(ReadyImage::HomeAssistant),
            },
            network: match dto.network {
                VmNetworkDto::Home => VmNetwork::Home,
                VmNetworkDto::Private => VmNetwork::Private,
            },
        })
    }
}

/// `POST /api/v1/vms`: 202 once checked; the machine appears in the list's
/// `creating` part until it boots (or says why it failed).
pub async fn handle(
    State(state): State<VmsState>,
    body: Result<Json<CreateVmDto>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let Json(input) = body?;
    state.create.execute(input.try_into()?).await?;
    Ok(StatusCode::ACCEPTED)
}
