use axum::extract::{Path, State};
use axum::http::StatusCode;
use lar_domain::store::SourceId;

use super::StoreState;
use crate::error::ApiError;

/// `DELETE /api/v1/store/sources/{id}`: forgets an added source and its apps
/// (204); 409 `store_source_builtin` for the built-in one.
pub async fn handle(State(state): State<StoreState>, Path(id): Path<String>) -> Result<StatusCode, ApiError> {
    let id = SourceId::parse(&id)?;
    state.remove_source.execute(&id).await?;
    Ok(StatusCode::NO_CONTENT)
}
