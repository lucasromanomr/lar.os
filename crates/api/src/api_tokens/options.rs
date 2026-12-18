use axum::extract::{Path, State};
use axum::{Extension, Json};
use lar_domain::api_tokens::ApiTokenOptions;
use lar_domain::auth::User;
use serde::Deserialize;
use ts_rs::TS;

use super::{ApiTokenDto, ApiTokensState};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/account/api-tokens/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApiTokenOptionsDto {
    /// Dry run: changes are described, never made.
    pub simulate: bool,
    /// Every change waits for approval, not only the sensitive ones.
    pub confirm_all: bool,
    /// Sensitive changes need no approval. Off when left out.
    #[serde(default)]
    pub skip_approval: bool,
}

/// `PATCH /api/v1/account/api-tokens/{id}`: turns simulation or "ask before every change"
/// on or off for one of one's own tokens.
pub async fn handle(
    State(state): State<ApiTokensState>,
    Extension(user): Extension<User>,
    Path(id): Path<i64>,
    Json(body): Json<ApiTokenOptionsDto>,
) -> Result<Json<ApiTokenDto>, ApiError> {
    let options = ApiTokenOptions {
        simulate: body.simulate,
        confirm_all: body.confirm_all,
        skip_approval: body.skip_approval,
    };
    let token = state.set_options.execute(user.id, id, options).await?;
    Ok(Json(token.into()))
}
