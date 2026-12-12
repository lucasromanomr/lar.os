//! Administrator-only update protection. Configuration values and passwords stay private.

use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_application::apps::ProtectionView;
use lar_domain::apps::{AppId, UpdateProtection};
use lar_domain::backups::{PlanId, SnapshotId};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::{AppJobsState, JobTicketDto};
use crate::error::ApiError;

/// A repository that includes this application and its data.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct ProtectionPlanDto {
    #[ts(type = "number")]
    id: i64,
    name: String,
}

/// Metadata for reviewing the exact configuration and images before recovery.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppRecoveryPointDto {
    #[ts(type = "number")]
    plan_id: i64,
    snapshot: String,
    created_at: String,
    version: Option<String>,
    configuration: String,
    images: Vec<String>,
    skipped: Vec<String>,
}

/// A required plan can be missing after its administrator removed it.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AppProtectionDto {
    required: bool,
    #[ts(type = "number | null")]
    plan_id: Option<i64>,
    plans: Vec<ProtectionPlanDto>,
    included: Vec<String>,
    skipped: Vec<String>,
    points: Vec<AppRecoveryPointDto>,
    can_restore_latest: bool,
}

impl From<ProtectionView> for AppProtectionDto {
    fn from(view: ProtectionView) -> Self {
        let paths =
            |items: Vec<std::path::PathBuf>| items.into_iter().map(|p| p.display().to_string()).collect();
        Self {
            required: view.policy != UpdateProtection::Off,
            plan_id: match view.policy {
                UpdateProtection::Required(id) => Some(id.0),
                _ => None,
            },
            plans: view
                .plans
                .into_iter()
                .map(|(id, name)| ProtectionPlanDto { id: id.0, name })
                .collect(),
            included: paths(view.coverage.paths),
            skipped: paths(view.coverage.skipped),
            points: view
                .points
                .into_iter()
                .map(|point| AppRecoveryPointDto {
                    plan_id: point.plan.0,
                    snapshot: point.snapshot.to_string(),
                    created_at: OffsetDateTime::from(point.created_at)
                        .format(&Rfc3339)
                        .unwrap_or_default(),
                    version: point.version,
                    configuration: point.rendered.as_str().to_owned(),
                    images: point
                        .images
                        .into_iter()
                        .map(|(name, image)| format!("{name} · {image}"))
                        .collect(),
                    skipped: point.skipped,
                })
                .collect(),
            can_restore_latest: view.can_restore_latest,
        }
    }
}

/// Require a selected plan, or explicitly turn protection off.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AppProtectionRequest {
    required: bool,
    #[ts(type = "number | null")]
    plan_id: Option<i64>,
}

/// A restore must identify the reviewed plan and full snapshot.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct AppRecoveryRequest {
    #[ts(type = "number")]
    plan_id: i64,
    snapshot: String,
    confirmed: bool,
}

pub(super) async fn get(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
) -> Result<Json<AppProtectionDto>, ApiError> {
    Ok(Json(state.update.protection(&AppId::parse(&id)?).await?.into()))
}

pub(super) async fn put(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    Json(req): Json<AppProtectionRequest>,
) -> Result<StatusCode, ApiError> {
    if req.required != req.plan_id.is_some() {
        return Err(lar_domain::DomainError::invalid(
            "app_protection_plan",
            "choose a plan or explicitly disable protection",
        )
        .into());
    }
    state
        .update
        .configure_protection(&AppId::parse(&id)?, req.plan_id.map(PlanId))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub(super) async fn recover(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    Json(req): Json<AppRecoveryRequest>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let ticket = state
        .update
        .recover_protection(
            &AppId::parse(&id)?,
            PlanId(req.plan_id),
            SnapshotId::parse(&req.snapshot)?,
            req.confirmed,
        )
        .await?;
    Ok(JobTicketDto::accepted(ticket))
}
