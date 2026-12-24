//! `/api/v1/account`: the signed-in person's own profile, avatar, password and sessions.
//! Every route needs a session (it sits in the `protect` group).

mod avatar;
mod change_password;
mod profile;
mod sessions;
mod track;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::extract::DefaultBodyLimit;
use axum::http::HeaderMap;
use axum::routing::{delete, get, post};
use lar_application::account::{
    ChangePassword, GetAvatar, GetProfile, ListSessions, RevokeOtherSessions, RevokeSession, SetAvatar,
    TouchSession, UpdateProfile,
};
use lar_domain::DomainError;
use lar_domain::account::Avatar;
use lar_domain::auth::{SessionReach, SessionToken};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

pub use change_password::ChangePasswordDto;
pub use profile::{ProfileDto, UpdateProfileDto};
pub use sessions::{RevokedSessionsDto, SessionDto};
pub use track::track_sessions;

/// Use cases of the account feature.
#[derive(Debug, Clone)]
pub struct AccountState {
    pub profile: GetProfile,
    pub update_profile: UpdateProfile,
    pub avatar: GetAvatar,
    pub set_avatar: SetAvatar,
    pub change_password: ChangePassword,
    pub sessions: ListSessions,
    pub revoke: RevokeSession,
    pub revoke_others: RevokeOtherSessions,
    pub touch: TouchSession,
}

/// Routes under `/api/v1/account`.
pub fn routes(state: AccountState) -> Router {
    Router::new()
        .route("/profile", get(profile::get).patch(profile::update))
        .route(
            "/avatar",
            get(avatar::get)
                .put(avatar::put)
                .delete(avatar::remove)
                // A little room above the image limit, so a too-big image gets its own error.
                .layer(DefaultBodyLimit::max(Avatar::MAX_BYTES + 64 * 1024)),
        )
        .route("/password", post(change_password::handle))
        .route("/sessions", get(sessions::list))
        .route("/sessions/{id}", delete(sessions::revoke))
        .route("/sessions/revoke-others", post(sessions::revoke_others))
        .with_state(state)
}

/// The token of the session making the request. Always there behind `protect`.
fn current_session(headers: &HeaderMap, reach: SessionReach) -> Result<SessionToken, DomainError> {
    crate::auth::read_token(headers, reach).ok_or(DomainError::Unauthorized)
}

/// RFC 3339 UTC, the API's date format.
pub(crate) fn rfc3339(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    OffsetDateTime::from_unix_timestamp(i64::try_from(secs).unwrap_or(i64::MAX))
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}
