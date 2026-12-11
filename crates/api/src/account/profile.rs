use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::account::Profile;
use lar_domain::auth::User;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{AccountState, rfc3339};
use crate::error::ApiError;

/// The signed-in user's profile.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ProfileDto {
    pub username: String,
    /// `null` when the user has not set one; show `username` then.
    pub display_name: Option<String>,
    /// When the avatar last changed (RFC 3339), `null` without one. Add it to the
    /// avatar URL so a new picture is not hidden by the cached old one.
    pub avatar_updated_at: Option<String>,
    pub created_at: String,
}

impl From<Profile> for ProfileDto {
    fn from(p: Profile) -> Self {
        Self {
            username: p.username.to_string(),
            display_name: p.display_name.map(|n| n.to_string()),
            avatar_updated_at: p.avatar_updated_at.map(rfc3339),
            created_at: rfc3339(p.created_at),
        }
    }
}

/// Body of `PATCH /api/v1/account/profile`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UpdateProfileDto {
    /// Blank clears it.
    pub display_name: String,
}

/// `GET /api/v1/account/profile`.
pub async fn get(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
) -> Result<Json<ProfileDto>, ApiError> {
    Ok(Json(state.profile.execute(user.id).await?.into()))
}

/// `PATCH /api/v1/account/profile`: answers the new profile.
pub async fn update(
    State(state): State<AccountState>,
    Extension(user): Extension<User>,
    Json(body): Json<UpdateProfileDto>,
) -> Result<Json<ProfileDto>, ApiError> {
    let profile = state.update_profile.execute(user.id, &body.display_name).await?;
    Ok(Json(profile.into()))
}
