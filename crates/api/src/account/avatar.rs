use axum::Extension;
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::header::{CACHE_CONTROL, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS};
use axum::response::IntoResponse;
use lar_domain::auth::User;

use super::{AccountState, ProfileDto};
use crate::error::ApiError;

/// `GET /api/v1/account/avatar`: the image, typed by its real format, never sniffed
/// further by the browser. The UI adds the change time to the URL, so caching is safe.
pub async fn get(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
) -> Result<impl IntoResponse, ApiError> {
    let avatar = state.avatar.execute(user.id).await?;
    Ok((
        [
            (CONTENT_TYPE, avatar.kind().mime()),
            (X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (CACHE_CONTROL, "private, max-age=31536000, immutable"),
        ],
        avatar.bytes().to_vec(),
    ))
}

/// `PUT /api/v1/account/avatar`: the body is the image file (PNG, JPEG or WebP).
pub async fn put(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
    body: Bytes,
) -> Result<Json<ProfileDto>, ApiError> {
    let profile = state.set_avatar.execute(user.id, Some(body.to_vec())).await?;
    Ok(Json(profile.into()))
}

/// `DELETE /api/v1/account/avatar`.
pub async fn remove(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
) -> Result<Json<ProfileDto>, ApiError> {
    Ok(Json(state.set_avatar.execute(user.id, None).await?.into()))
}
