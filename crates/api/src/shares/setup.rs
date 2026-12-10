use axum::Json;
use axum::extract::State;
use lar_domain::shares::SambaSetup;
use serde::Serialize;
use ts_rs::TS;

use super::{SharesState, run_detached};
use crate::error::ApiError;

/// What `POST /api/v1/shares/setup` did.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SambaSetupDto {
    /// `smb.conf` was changed (false: it already included LarOS's file).
    pub changed: bool,
    /// Samba reloaded or restarted. False means the include is in place but
    /// Samba is not serving it yet; running the setup again retries.
    pub reloaded: bool,
}

impl From<SambaSetup> for SambaSetupDto {
    fn from(setup: SambaSetup) -> Self {
        Self {
            changed: setup.changed,
            reloaded: setup.reloaded,
        }
    }
}

/// `POST /api/v1/shares/setup`: adds LarOS's `include =` line to `smb.conf`
/// and reloads Samba. Errors: `smb.conf` missing is `not_found`, Samba's check
/// refusing it is `invalid`, Samba (or `testparm`) missing is `unavailable`.
pub async fn handle(State(state): State<SharesState>) -> Result<Json<SambaSetupDto>, ApiError> {
    let setup = state.setup;
    let done = run_detached(async move { setup.execute().await }).await?;
    Ok(Json(done.into()))
}
