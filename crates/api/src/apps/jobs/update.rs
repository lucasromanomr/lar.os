use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::AppId;
use serde::Deserialize;
use ts_rs::TS;

use super::AppJobsState;
use super::dto::JobTicketDto;
use super::permissions_dto::PermissionsDto;
use crate::error::ApiError;

/// Optional body of `POST /api/v1/apps/{id}/update`.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateRequest {
    /// The update's permissions as the user saw and allowed them; required
    /// when the update says `approvalRequired`.
    #[serde(default)]
    #[ts(optional)]
    pub approved: Option<PermissionsDto>,
}

/// `POST /api/v1/apps/{id}/update`: starts updating an app; a failed update
/// goes back to the previous version by itself. An update that needs the
/// user's approval is refused with `app_permissions_unapproved` without it.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    body: Option<Json<UpdateRequest>>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let approved = body.and_then(|Json(b)| b.approved).map(Into::into);
    let ticket = state
        .update
        .execute(&AppId::parse(&id)?, approved.as_ref())
        .await?;
    Ok(JobTicketDto::accepted(ticket))
}
