//! Routes under `/api/v1/docker/space`: Docker's disk use, the cleanup
//! preview and the cleanup itself (`docs/features/docker-space.md`).

mod clean;
mod get_auto;
mod preview;
mod set_auto;
mod usage;

use axum::Router;
use axum::routing::{get, post};
use lar_application::docker_space::{
    CleanDockerSpace, GetAutoClean, GetDockerSpace, PreviewCleanup, SetAutoClean,
};
use lar_domain::docker_space::{CleanupItem, CleanupScope, ItemKind, KeepReason, KeptItem};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use clean::{CleanupReportDto, FailedItemDto};
pub use get_auto::AutoCleanDto;
pub use preview::CleanupPlanDto;
pub use set_auto::AutoCleanInputDto;
pub use usage::{CategoryUsageDto, DockerSpaceDto};

/// Use cases of the Docker space feature.
#[derive(Debug, Clone)]
pub struct DockerSpaceState {
    pub usage: GetDockerSpace,
    pub preview: PreviewCleanup,
    pub clean: CleanDockerSpace,
    pub get_auto: GetAutoClean,
    pub set_auto: SetAutoClean,
}

/// Routes under `/api/v1/docker/space`.
pub fn routes(state: DockerSpaceState) -> Router {
    Router::new()
        .route("/", get(usage::handle))
        .route("/preview", post(preview::handle))
        .route("/clean", post(clean::handle))
        .route("/auto", get(get_auto::handle).put(set_auto::handle))
        .with_state(state)
}

/// Body of the preview and the cleanup: the categories to clean.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct CleanupScopeDto {
    pub images: bool,
    pub volumes: bool,
    pub build_cache: bool,
    pub stopped_containers: bool,
}

impl From<CleanupScopeDto> for CleanupScope {
    fn from(d: CleanupScopeDto) -> Self {
        Self {
            images: d.images,
            volumes: d.volumes,
            build_cache: d.build_cache,
            stopped_containers: d.stopped_containers,
        }
    }
}

/// A cleanup category.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum CleanupKindDto {
    Container,
    Image,
    Volume,
    BuildCache,
}

impl From<ItemKind> for CleanupKindDto {
    fn from(k: ItemKind) -> Self {
        match k {
            ItemKind::Container => Self::Container,
            ItemKind::Image => Self::Image,
            ItemKind::Volume => Self::Volume,
            ItemKind::BuildCache => Self::BuildCache,
        }
    }
}

/// Something a cleanup removes or removed.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CleanupItemDto {
    pub kind: CleanupKindDto,
    /// Docker's id; a volume's name; `build-cache` for the build cache.
    pub id: String,
    /// A container's name, an image's tag, a volume's name.
    pub name: String,
    #[ts(type = "number")]
    pub size_bytes: u64,
}

impl From<CleanupItem> for CleanupItemDto {
    fn from(i: CleanupItem) -> Self {
        Self {
            kind: i.kind.into(),
            id: i.id,
            name: i.name,
            size_bytes: i.size,
        }
    }
}

/// Why a rule kept an item.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum KeepReasonDto {
    InUse,
    AppImage,
    Rollback,
    Legacy,
    InstalledApp,
    System,
    ProjectActive,
    UnknownOwner,
}

impl From<KeepReason> for KeepReasonDto {
    fn from(r: KeepReason) -> Self {
        match r {
            KeepReason::InUse => Self::InUse,
            KeepReason::AppImage => Self::AppImage,
            KeepReason::Rollback => Self::Rollback,
            KeepReason::Legacy => Self::Legacy,
            KeepReason::InstalledApp => Self::InstalledApp,
            KeepReason::System => Self::System,
            KeepReason::ProjectActive => Self::ProjectActive,
            KeepReason::UnknownOwner => Self::UnknownOwner,
        }
    }
}

/// An item that stays, with the reason.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct KeptItemDto {
    pub item: CleanupItemDto,
    pub reason: KeepReasonDto,
}

impl From<KeptItem> for KeptItemDto {
    fn from(k: KeptItem) -> Self {
        Self {
            item: k.item.into(),
            reason: k.reason.into(),
        }
    }
}
