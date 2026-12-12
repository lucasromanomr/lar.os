//! Administrators can list home usage. Members get a single row bound to their session.
use super::AppAccessState;
use crate::error::ApiError;
use axum::{
    Extension, Json,
    extract::{Path, State},
    http::StatusCode,
};
use lar_domain::app_access::HomeSize;
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct MemberSpaceDto {
    #[ts(type = "number")]
    user: i64,
    username: String,
    #[ts(type = "number | null")]
    limit_mib: Option<i64>,
    #[ts(type = "number | null")]
    bytes: Option<i64>,
    partial: bool,
    #[ts(type = "number | null")]
    sampled_at: Option<i64>,
}

impl From<HomeSize> for MemberSpaceDto {
    fn from(home: HomeSize) -> Self {
        Self {
            user: home.user,
            username: home.username.to_string(),
            limit_mib: home.limit_mib,
            bytes: home.bytes,
            partial: home.partial,
            sampled_at: home.sampled_at,
        }
    }
}

pub(super) async fn list(State(state): State<AppAccessState>) -> Result<Json<Vec<MemberSpaceDto>>, ApiError> {
    Ok(Json(
        state
            .usage
            .read(None)
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

pub(super) async fn mine(
    State(state): State<AppAccessState>,
    Extension(actor): Extension<User>,
) -> Result<Json<Vec<MemberSpaceDto>>, ApiError> {
    Ok(Json(
        state
            .usage
            .read(Some(actor.id))
            .await?
            .into_iter()
            .map(Into::into)
            .collect(),
    ))
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Limit {
    limit_mib: Option<i64>,
}

pub(super) async fn configure(
    State(state): State<AppAccessState>,
    Path(user): Path<i64>,
    Json(value): Json<Limit>,
) -> Result<StatusCode, ApiError> {
    state.usage.configure(user, value.limit_mib).await?;
    Ok(StatusCode::NO_CONTENT)
}
