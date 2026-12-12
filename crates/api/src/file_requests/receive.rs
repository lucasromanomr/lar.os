//! POST one raw file with a fixed length. Neither the name nor the secret enters a URI.
use super::{FileRequestsState, token};
use crate::error::ApiError;
use axum::{
    body::Body,
    extract::State,
    http::{HeaderMap, StatusCode, header},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use futures_util::TryStreamExt;
use lar_domain::{DomainError, files::ByteStream};

pub async fn handle(
    State(state): State<FileRequestsState>,
    headers: HeaderMap,
    body: Body,
) -> Result<StatusCode, ApiError> {
    let token = token(&headers)?;
    let name = headers
        .get("x-file-name")
        .and_then(|v| URL_SAFE_NO_PAD.decode(v.as_bytes()).ok())
        .and_then(|v| String::from_utf8(v).ok())
        .ok_or_else(|| DomainError::Invalid("invalid file name".into()))?;
    let size = headers
        .get(header::CONTENT_LENGTH)
        .and_then(|s| s.to_str().ok())
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| DomainError::Invalid("expected file length".into()))?;
    let stream = ByteStream::new(body.into_data_stream().map_err(std::io::Error::other));
    state.receive(&token, &name, size, stream).await?;
    Ok(StatusCode::NO_CONTENT)
}
