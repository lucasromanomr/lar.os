use axum::Json;
use axum::extract::{Path, State};

use super::{AutomationOutcomeDto, AutomationsState};
use crate::error::ApiError;

/// `POST /api/v1/automations/{id}/run`: runs it now, even when it is off. A failed action is
/// not an HTTP error: it comes back in `error`, as it is recorded.
pub async fn handle(
    State(state): State<AutomationsState>,
    Path(id): Path<i64>,
) -> Result<Json<AutomationOutcomeDto>, ApiError> {
    // Run in a task of its own so a client that hangs up cannot leave the run half recorded.
    let run = state.run;
    let outcome = tokio::spawn(async move { run.execute(id).await })
        .await
        .map_err(|e| lar_domain::DomainError::external("automation run", e))??;
    Ok(Json(outcome.into()))
}
