use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::apps::{AppDependency, AppId};

use super::{AppDependencyDto, AppsState};
use crate::error::ApiError;

pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Json(links): Json<Vec<AppDependencyDto>>,
) -> Result<StatusCode, ApiError> {
    let id = AppId::parse(&id)?;
    let links = links
        .into_iter()
        .map(AppDependency::try_from)
        .collect::<Result<Vec<_>, _>>()?;
    state.control.set_dependencies(&id, &links).await?;
    Ok(StatusCode::NO_CONTENT)
}
