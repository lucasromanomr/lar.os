use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;

use super::{AuthState, cookie};
use crate::error::ApiError;

/// `POST /api/v1/auth/logout`: end the session, if any, and clear the cookie.
pub async fn handle(
    State(state): State<AuthState>,
    cookie::Reach(reach): cookie::Reach,
    headers: HeaderMap,
) -> Result<impl IntoResponse, ApiError> {
    if let Some(token) = cookie::read_token(&headers, reach) {
        state.logout.execute(&token).await?;
    }
    Ok((StatusCode::NO_CONTENT, cookie::cleared(&headers)))
}
