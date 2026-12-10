//! `GET /api/v1/apps/{id}/versions`: the build each service runs.

use axum::Json;
use axum::extract::{Path, State};
use lar_application::apps::AppVersions;
use lar_domain::apps::{AppId, ServiceImage, UpdateKind};
use serde::Serialize;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::AppJobsState;
use crate::error::ApiError;

/// What is newer for an image: another version, or a new build of the same moving tag.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum UpdateKindDto {
    Version,
    NewBuild,
}

/// The image one service runs, and what is newer for it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ServiceImageDto {
    pub service: String,
    /// Repository without the tag.
    pub image: String,
    pub tag: Option<String>,
    /// Whether the tag is a moving pointer such as `latest`.
    pub moving: bool,
    /// Whether the app runs a pinned build of this image.
    pub pinned: bool,
    /// The image's version label, else a fixed tag, else the short digest.
    pub current_version: String,
    /// Short digest of the build in use (`sha256:ab12cd34`).
    pub current_digest: Option<String>,
    /// When the build in use was made (RFC 3339).
    pub built_at: Option<String>,
    /// `null` when nothing newer was found.
    pub kind: Option<UpdateKindDto>,
    /// The version an update brings, when known (never for a new build).
    pub available_version: Option<String>,
    /// Short digest of the new build.
    pub available_digest: Option<String>,
}

impl From<ServiceImage> for ServiceImageDto {
    fn from(s: ServiceImage) -> Self {
        let available = s.available;
        Self {
            service: s.service,
            image: s.image,
            tag: s.tag,
            moving: s.moving,
            pinned: s.pinned,
            current_version: s.current_version,
            current_digest: s.current_digest,
            built_at: s.built.and_then(|b| b.format(&Rfc3339).ok()),
            kind: available.as_ref().map(|a| match a.kind {
                UpdateKind::Version => UpdateKindDto::Version,
                UpdateKind::NewBuild => UpdateKindDto::NewBuild,
            }),
            available_version: available.as_ref().and_then(|a| a.version.clone()),
            available_digest: available.and_then(|a| a.digest),
        }
    }
}

/// An app's images as they run now.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppVersionsDto {
    /// Whether the app runs pinned builds instead of following its tags.
    pub pinned: bool,
    pub services: Vec<ServiceImageDto>,
}

impl From<AppVersions> for AppVersionsDto {
    fn from(v: AppVersions) -> Self {
        Self {
            pinned: v.pinned,
            services: v.services.into_iter().map(Into::into).collect(),
        }
    }
}

/// Reads the images from Docker now; what is newer comes from the last daily check.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<AppVersionsDto>, ApiError> {
    Ok(Json(state.versions.execute(&AppId::parse(&id)?).await?.into()))
}
