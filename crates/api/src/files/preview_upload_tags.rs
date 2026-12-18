//! Match a sample name against draft rules without reading or writing a file.

use axum::Json;
use axum::extract::Query;
use lar_domain::files::FileName;
use serde::Deserialize;

use super::upload_tags::{UploadTagRuleDto, parse};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct SampleQuery {
    name: String,
}

pub async fn handle(
    Query(q): Query<SampleQuery>,
    Json(draft): Json<Vec<UploadTagRuleDto>>,
) -> Result<Json<Option<&'static str>>, ApiError> {
    let name = FileName::parse(&q.name)?;
    Ok(Json(parse(&draft)?.matching(&name).map(|color| color.as_str())))
}
