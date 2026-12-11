//! Routes of two-factor sign-in. Three groups, mounted apart:
//! - [`routes`] under `/api/v1/account/two-factor`: one's own setup, members included;
//! - [`admin_routes`] under `/api/v1/two-factor`: administrators reset a locked-out user;
//! - [`public_routes`] under `/api/v1/auth/two-factor`: the code step of sign-in, before
//!   any session exists.

mod confirm;
mod list_users;
mod recovery_codes;
mod reset_user;
mod setup;
mod sign_in;
mod status;
mod turn_off;

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::two_factor::{
    BeginSetup, ConfirmSetup, FinishSignIn, GetTwoFactor, ListTwoFactorUsers, RenewRecoveryCodes,
    ResetTwoFactor, TurnOffTwoFactor,
};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use sign_in::{LoginReplyDto, SecondFactorChallengeDto};

/// Where [`routes`] are mounted.
pub const ACCOUNT_PREFIX: &str = "/api/v1/account/two-factor";
/// Where [`admin_routes`] are mounted.
pub const ADMIN_PREFIX: &str = "/api/v1/two-factor";
/// Where [`public_routes`] are mounted.
pub const PUBLIC_PREFIX: &str = "/api/v1/auth/two-factor";

/// Use cases of the two-factor feature.
#[derive(Debug, Clone)]
pub struct TwoFactorState {
    pub status: GetTwoFactor,
    pub begin: BeginSetup,
    pub confirm: ConfirmSetup,
    pub turn_off: TurnOffTwoFactor,
    pub renew: RenewRecoveryCodes,
    pub finish: FinishSignIn,
    pub list_users: ListTwoFactorUsers,
    pub reset: ResetTwoFactor,
}

/// One's own two-factor settings; needs a session.
pub fn routes(state: TwoFactorState) -> Router {
    Router::new()
        .route("/", get(status::handle))
        .route("/setup", post(setup::handle))
        .route("/confirm", post(confirm::handle))
        .route("/off", post(turn_off::handle))
        .route("/recovery-codes", post(recovery_codes::handle))
        .with_state(state)
}

/// Administrators' view of other users; needs a session (members are refused upstream).
pub fn admin_routes(state: TwoFactorState) -> Router {
    Router::new()
        .route("/users", get(list_users::handle))
        .route("/users/{id}", delete(reset_user::handle))
        .with_state(state)
}

/// The code step of sign-in; no session yet.
pub fn public_routes(state: TwoFactorState) -> Router {
    Router::new().route("/", post(sign_in::handle)).with_state(state)
}

/// Body carrying the current password.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct PasswordDto {
    pub password: String,
}

impl std::fmt::Debug for PasswordDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PasswordDto { *** }")
    }
}

/// Recovery codes, shown once right after they are made.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct RecoveryCodesDto {
    pub recovery_codes: Vec<String>,
}
