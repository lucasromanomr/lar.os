use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::apps::AppId;
use serde::Deserialize;

use super::AppJobsState;
use super::dto::JobTicketDto;
use crate::error::ApiError;

/// Query of `DELETE /api/v1/apps/{id}`, kept as text so bad values get our JSON error.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoveParams {
    delete_data: Option<String>,
}

/// `DELETE /api/v1/apps/{id}?deleteData=true`: starts removing an app. Its
/// data folder stays unless `deleteData` is `true`.
pub async fn handle(
    State(state): State<AppJobsState>,
    Path(id): Path<String>,
    Query(p): Query<RemoveParams>,
) -> Result<(StatusCode, Json<JobTicketDto>), ApiError> {
    let id = AppId::parse(&id)?;
    let delete_data = match p.delete_data.as_deref() {
        None | Some("false" | "0") => false,
        Some("true" | "1") => true,
        Some(_) => {
            return Err(DomainError::Invalid("deleteData must be true or false".into()).into());
        }
    };
    let ticket = state.remove.execute(&id, delete_data).await?;
    Ok(JobTicketDto::accepted(ticket))
}
