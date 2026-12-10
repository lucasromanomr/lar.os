use axum::Json;
use axum::extract::State;
use axum::extract::rejection::JsonRejection;
use axum::http::header::SET_COOKIE;
use axum::http::{HeaderMap, StatusCode};
use axum::response::IntoResponse;

use super::{AuthState, AuthUserDto, CredentialsDto, cookie};
use crate::error::ApiError;

/// `POST /api/v1/auth/setup`: create the administrator on first run and sign in.
pub async fn handle(
    State(state): State<AuthState>,
    headers: HeaderMap,
    body: Result<Json<CredentialsDto>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) = body?;
    let signed_in = state.setup.execute(&body.username, &body.password).await?;
    Ok((
        StatusCode::CREATED,
        [(SET_COOKIE, cookie::session(&signed_in.token, &headers))],
        Json(AuthUserDto::from(signed_in.user)),
    ))
}
