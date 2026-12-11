use axum::extract::State;
use axum::{Extension, Json};
use lar_domain::auth::User;
use lar_domain::passkeys::Passkey;
use serde::Serialize;
use ts_rs::TS;

use super::PasskeysState;
use crate::account::rfc3339;
use crate::error::ApiError;

/// A passkey in the Account list.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PasskeyDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    /// Host name it works on.
    pub rp_id: String,
    /// Synced to the user's other devices.
    pub backed_up: bool,
    pub created_at: String,
    pub last_used_at: Option<String>,
}

impl From<Passkey> for PasskeyDto {
    fn from(p: Passkey) -> Self {
        Self {
            id: p.id,
            name: p.name,
            rp_id: p.rp_id,
            backed_up: p.backed_up,
            created_at: rfc3339(p.created_at),
            last_used_at: p.last_used_at.map(rfc3339),
        }
    }
}

/// `GET /api/v1/account/passkeys`: the signed-in user's passkeys, oldest first.
pub async fn handle(
    State(state): State<PasskeysState>,
    Extension(user): Extension<User>,
) -> Result<Json<Vec<PasskeyDto>>, ApiError> {
    let list = state.list.execute(user.id).await?;
    Ok(Json(list.into_iter().map(PasskeyDto::from).collect()))
}
