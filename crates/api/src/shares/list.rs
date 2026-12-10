use axum::Json;
use axum::extract::State;

use super::{SambaStatusDto, SharesOverviewDto, SharesState};
use crate::error::ApiError;

/// `GET /api/v1/shares`: every share and Samba's status.
pub async fn handle(State(state): State<SharesState>) -> Result<Json<SharesOverviewDto>, ApiError> {
    let overview = state.list.execute().await?;
    Ok(Json(SharesOverviewDto {
        shares: overview.shares.into_iter().map(Into::into).collect(),
        status: SambaStatusDto::new(overview.status, overview.config_path),
    }))
}
