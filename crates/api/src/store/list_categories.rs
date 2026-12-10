use axum::Json;
use axum::extract::State;
use lar_domain::store::StoreCategory;
use serde::Serialize;
use ts_rs::TS;

use super::StoreState;
use crate::error::ApiError;

/// One category of `GET /api/v1/store/categories`, with the apps this server can install.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct StoreCategoryDto {
    pub name: String,
    /// Material Design Icons name suggested by the catalog.
    pub icon: Option<String>,
    pub count: u32,
}

impl From<StoreCategory> for StoreCategoryDto {
    fn from(c: StoreCategory) -> Self {
        Self {
            name: c.name,
            icon: c.icon,
            count: c.count,
        }
    }
}

pub async fn handle(State(state): State<StoreState>) -> Result<Json<Vec<StoreCategoryDto>>, ApiError> {
    let categories = state.list_categories.execute().await?;
    Ok(Json(categories.into_iter().map(Into::into).collect()))
}
