//! Restore the automatic name for an installed app.

use axum::{
    extract::{Path, State},
    http::StatusCode,
};
use lar_domain::{apps::AppId, cloudflare::AppAddressChange};

use super::AppAddressesState;
use crate::error::ApiError;

pub(super) async fn handle(
    State(state): State<AppAddressesState>,
    Path(id): Path<String>,
) -> Result<StatusCode, ApiError> {
    state
        .edit
        .execute(&AppId::parse(&id)?, AppAddressChange::Label(None))
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
