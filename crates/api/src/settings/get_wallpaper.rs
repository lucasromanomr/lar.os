use axum::body::Body;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};

use super::SettingsState;
use crate::error::ApiError;

/// `GET /api/v1/settings/wallpaper`: the uploaded image, streamed. 404 while a built-in one is selected.
pub async fn handle(State(state): State<SettingsState>) -> Result<Response, ApiError> {
    let (kind, body) = state.get_wallpaper.execute().await?;
    let headers = [
        (
            header::CONTENT_TYPE,
            HeaderValue::from_static(kind.content_type()),
        ),
        // The same URL serves every upload: always check with the server before reusing a copy.
        (header::CACHE_CONTROL, HeaderValue::from_static("no-cache")),
        (
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ),
    ];
    Ok((headers, Body::from_stream(body)).into_response())
}
