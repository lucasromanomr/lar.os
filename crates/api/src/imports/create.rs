use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use lar_domain::imports::{ImportFilter, ImportMode, ImportRequest, Organize};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{ImportJobDto, ImportsState};
use crate::error::ApiError;

/// Copy keeps the source; move deletes each file once copied.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ImportModeDto {
    Copy,
    Move,
}

/// All files, or photos and videos only.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(export)]
pub enum ImportFilterDto {
    All,
    Media,
}

/// Keep the source folders, or sort into `YYYY/MM`.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, TS)]
#[serde(rename_all = "kebab-case")]
#[ts(export)]
pub enum OrganizeDto {
    None,
    ByDate,
}

/// Body of `POST /api/v1/imports`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateImportDto {
    /// Relative to the files root, usually under `Volumes/`.
    pub source: String,
    /// An existing folder, relative to the files root, not inside the source.
    pub destination: String,
    pub mode: ImportModeDto,
    pub filter: ImportFilterDto,
    pub organize: OrganizeDto,
    /// Defaults to `true`.
    #[serde(default = "yes")]
    #[ts(optional)]
    pub skip_duplicates: Option<bool>,
}

fn yes() -> Option<bool> {
    Some(true)
}

/// `POST /api/v1/imports`: `202` with the queued job.
pub async fn handle(
    State(state): State<ImportsState>,
    Json(body): Json<CreateImportDto>,
) -> Result<(StatusCode, Json<ImportJobDto>), ApiError> {
    let request = ImportRequest::new(
        RelativePath::parse(&body.source)?,
        RelativePath::parse(&body.destination)?,
        body.mode.into(),
        body.filter.into(),
        body.organize.into(),
        body.skip_duplicates.unwrap_or(true),
    )?;
    // Saved and queued in its own task, so a client that hangs up cannot leave
    // a saved job that never reaches the worker.
    let job = tokio::spawn(async move { state.submit.execute(request).await })
        .await
        .map_err(|e| DomainError::external("import submit", e))??;
    Ok((StatusCode::ACCEPTED, Json(job.into())))
}

impl From<ImportModeDto> for ImportMode {
    fn from(m: ImportModeDto) -> Self {
        match m {
            ImportModeDto::Copy => Self::Copy,
            ImportModeDto::Move => Self::Move,
        }
    }
}

impl From<ImportMode> for ImportModeDto {
    fn from(m: ImportMode) -> Self {
        match m {
            ImportMode::Copy => Self::Copy,
            ImportMode::Move => Self::Move,
        }
    }
}

impl From<ImportFilterDto> for ImportFilter {
    fn from(f: ImportFilterDto) -> Self {
        match f {
            ImportFilterDto::All => Self::All,
            ImportFilterDto::Media => Self::Media,
        }
    }
}

impl From<ImportFilter> for ImportFilterDto {
    fn from(f: ImportFilter) -> Self {
        match f {
            ImportFilter::All => Self::All,
            ImportFilter::Media => Self::Media,
        }
    }
}

impl From<OrganizeDto> for Organize {
    fn from(o: OrganizeDto) -> Self {
        match o {
            OrganizeDto::None => Self::None,
            OrganizeDto::ByDate => Self::ByDate,
        }
    }
}

impl From<Organize> for OrganizeDto {
    fn from(o: Organize) -> Self {
        match o {
            Organize::None => Self::None,
            Organize::ByDate => Self::ByDate,
        }
    }
}
