use axum::extract::State;
use axum::http::StatusCode;
use axum::{Extension, Json};
use lar_application::api_tokens::NewTokenRequest;
use lar_domain::api_tokens::{ApiTokenLifetime, ApiTokenName};
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ApiTokenDto, ApiTokenScopeDto, ApiTokensState};
use crate::error::ApiError;

/// Body of `POST /api/v1/account/api-tokens`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateApiTokenDto {
    pub name: String,
    pub scope: ApiTokenScopeDto,
    /// Days until it expires, 1 to 365; `null` for a token that lasts until revoked.
    pub days: Option<u16>,
}

/// A token just made. `secret` is shown this once and cannot be read again.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedApiTokenDto {
    pub token: ApiTokenDto,
    pub secret: String,
}

impl std::fmt::Debug for CreatedApiTokenDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreatedApiTokenDto")
            .field("token", &self.token)
            .finish_non_exhaustive()
    }
}

/// `POST /api/v1/account/api-tokens`: makes a token for the signed-in account.
pub async fn handle(
    State(state): State<ApiTokensState>,
    Extension(user): Extension<User>,
    Json(body): Json<CreateApiTokenDto>,
) -> Result<(StatusCode, Json<CreatedApiTokenDto>), ApiError> {
    let request = NewTokenRequest {
        name: ApiTokenName::parse(&body.name)?,
        scope: body.scope.into(),
        lifetime: ApiTokenLifetime::days(body.days)?,
    };
    let made = state.create.execute(user.id, request).await?;
    let reply = CreatedApiTokenDto {
        token: made.token.into(),
        secret: made.secret.reveal(),
    };
    Ok((StatusCode::CREATED, Json(reply)))
}
