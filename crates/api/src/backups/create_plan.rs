use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_application::backups::PlanOverview;
use lar_domain::backups::{BackupPassword, NewPlan, RepoOpening};
use lar_domain::files::RelativePath;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{BackupsState, PlanDto, PlanSettingsDto, detached};
use crate::error::ApiError;

/// Body of `POST /api/v1/backups/plans`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NewPlanDto {
    pub settings: PlanSettingsDto,
    /// A folder of Files: empty, missing, or holding earlier copies.
    pub folder: String,
    /// 12 to 256 characters; opens earlier copies when the folder has some.
    pub password: String,
}

/// Answer of `POST /api/v1/backups/plans`.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedPlanDto {
    pub plan: PlanDto,
    /// The folder already held copies, now listed under this plan.
    pub opened: bool,
}

/// `POST /api/v1/backups/plans`: `201` with the plan.
pub async fn handle(
    State(state): State<BackupsState>,
    Json(dto): Json<NewPlanDto>,
) -> Result<(StatusCode, Json<CreatedPlanDto>), ApiError> {
    let plan = NewPlan {
        settings: dto.settings.parse()?,
        folder: RelativePath::parse(&dto.folder)?,
        password: BackupPassword::parse(&dto.password)?,
    };
    let create = state.create;
    let (plan, opening) = detached("backup plan creation", async move { create.execute(plan).await }).await?;
    // The page reloads the overview, which carries the next run.
    let plan = PlanOverview {
        plan,
        last_run: None,
        next_run: None,
    };
    Ok((
        StatusCode::CREATED,
        Json(CreatedPlanDto {
            plan: plan.into(),
            opened: opening == RepoOpening::Opened,
        }),
    ))
}
