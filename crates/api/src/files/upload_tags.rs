//! Read the upload tag rules of a personal folder.

use axum::Json;
use axum::extract::Query;
use lar_domain::DomainError;
use lar_domain::files::{RelativePath, UploadTagRules};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::Files;
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct FolderQuery {
    #[serde(default)]
    pub path: String,
    pub space: Option<i64>,
}

impl FolderQuery {
    pub fn personal_path(self) -> Result<RelativePath, DomainError> {
        if self.space.is_some() {
            return Err(DomainError::Forbidden);
        }
        RelativePath::parse(&self.path)
    }
}

/// One extension and the colour for future uploads.
#[derive(Debug, Deserialize, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UploadTagRuleDto {
    pub extension: String,
    pub color: String,
}

pub(super) fn parse(rules: &[UploadTagRuleDto]) -> Result<UploadTagRules, DomainError> {
    UploadTagRules::parse(rules.iter().map(|r| (r.extension.as_str(), r.color.as_str())))
}

pub async fn handle(
    Files(state): Files,
    Query(q): Query<FolderQuery>,
) -> Result<Json<Vec<UploadTagRuleDto>>, ApiError> {
    let rules = state.upload_tags.load(&q.personal_path()?).await?;
    Ok(Json(
        rules
            .entries()
            .iter()
            .map(|(extension, color)| UploadTagRuleDto {
                extension: extension.clone(),
                color: color.as_str().into(),
            })
            .collect(),
    ))
}
