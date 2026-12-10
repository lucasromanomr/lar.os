//! `/exposures`: publish apps on the tailnet or through Funnel.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_application::tailscale::{ExposureRequest, ExposureView};
use lar_domain::tailscale::ExposureMode;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::TailscaleState;
use crate::error::ApiError;

/// Who can reach a published app.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ExposureModeDto {
    /// Devices on the tailnet only.
    Tailnet,
    /// The whole internet (Tailscale Funnel).
    Funnel,
}

/// A published app.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ExposureDto {
    #[ts(type = "number")]
    pub id: i64,
    #[ts(type = "number")]
    pub route_id: i64,
    pub mode: ExposureModeDto,
    /// HTTPS port on the `ts.net` name: the app is at `https://<dnsName>:<port>`.
    pub port: u16,
    /// Tailscale serves it right now.
    pub active: bool,
}

/// Body of `POST /exposures`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateExposureRequest {
    #[ts(type = "number")]
    pub route_id: i64,
    pub mode: ExposureModeDto,
    pub port: u16,
    /// Must be `true` for Funnel: the app goes on the internet.
    #[serde(default)]
    pub confirm_funnel: bool,
}

fn mode(m: ExposureModeDto) -> ExposureMode {
    match m {
        ExposureModeDto::Tailnet => ExposureMode::Tailnet,
        ExposureModeDto::Funnel => ExposureMode::Funnel,
    }
}

impl From<ExposureView> for ExposureDto {
    fn from(v: ExposureView) -> Self {
        let e = v.exposure;
        Self {
            id: e.id,
            route_id: e.route_id,
            mode: match e.mode {
                ExposureMode::Tailnet => ExposureModeDto::Tailnet,
                ExposureMode::Funnel => ExposureModeDto::Funnel,
            },
            port: e.port.get(),
            active: v.active,
        }
    }
}

/// `GET /api/v1/tailscale/exposures`.
pub async fn list(State(state): State<TailscaleState>) -> Result<Json<Vec<ExposureDto>>, ApiError> {
    let all = state.list_exposures.execute().await?;
    Ok(Json(all.into_iter().map(ExposureDto::from).collect()))
}

/// `POST /api/v1/tailscale/exposures`: 201 with the new exposure.
pub async fn create(
    State(state): State<TailscaleState>,
    Json(req): Json<CreateExposureRequest>,
) -> Result<(StatusCode, Json<ExposureDto>), ApiError> {
    let exposure = state
        .create_exposure
        .execute(ExposureRequest {
            route_id: req.route_id,
            mode: mode(req.mode),
            port: req.port,
            confirm_funnel: req.confirm_funnel,
        })
        .await?;
    let view = ExposureView {
        exposure,
        active: true,
    };
    Ok((StatusCode::CREATED, Json(view.into())))
}

/// `DELETE /api/v1/tailscale/exposures/{id}`: 204.
pub async fn delete(
    State(state): State<TailscaleState>,
    Path(id): Path<i64>,
) -> Result<StatusCode, ApiError> {
    state.delete_exposure.execute(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
