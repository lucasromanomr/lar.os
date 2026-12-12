//! Generate an upload link. Only the first response contains the token.
use super::{FileRequestDto, FileRequestsState};
use crate::error::ApiError;
use axum::{Json, extract::State, http::StatusCode};
use lar_domain::file_requests::Limits;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The link lifetime in seconds and upload budgets in bytes.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
#[ts(export)]
pub struct NewFileRequestDto {
    #[ts(type = "number")]
    lifetime: i64,
    #[ts(type = "number")]
    total: i64,
    #[ts(type = "number")]
    per_file: i64,
}

/// The owner copies the URL once. Its fragment is never sent in HTTP paths.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedFileRequestDto {
    request: FileRequestDto,
    url_path: String,
}

pub async fn handle(
    State(state): State<FileRequestsState>,
    Json(input): Json<NewFileRequestDto>,
) -> Result<(StatusCode, Json<CreatedFileRequestDto>), ApiError> {
    let (r, token) = state
        .create(Limits {
            lifetime: input.lifetime,
            total: input.total,
            per_file: input.per_file,
        })
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(CreatedFileRequestDto {
            request: (r, true).into(),
            url_path: format!("/request#{}", token.to_text()),
        }),
    ))
}

impl std::fmt::Debug for CreatedFileRequestDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreatedFileRequestDto")
            .field("request", &self.request)
            .finish_non_exhaustive()
    }
}
