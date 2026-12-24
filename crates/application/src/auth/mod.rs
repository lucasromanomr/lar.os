mod authenticate;
mod get_auth_status;
mod login;
mod logout;
mod setup_admin;
mod sign_in_limits;

#[cfg(test)]
pub(crate) mod fakes;

pub use authenticate::Authenticate;
pub use get_auth_status::{AuthStatus, GetAuthStatus};
pub use login::{Login, LoginOutcome};
pub use logout::Logout;
pub use setup_admin::SetupAdmin;

use lar_domain::DomainError;
use lar_domain::auth::{Clock, SESSION_TTL, SessionReach, SessionStore, SessionToken, TokenSource, User};

/// Result of a successful setup or sign-in: who, and the token for their browser.
#[derive(Debug, Clone)]
pub struct SignedIn {
    pub user: User,
    pub token: SessionToken,
}

/// Opens a new session for `user`, valid for [`SESSION_TTL`] and only at `reach`.
pub(crate) async fn start_session(
    sessions: &dyn SessionStore,
    clock: &dyn Clock,
    tokens: &dyn TokenSource,
    user: User,
    reach: SessionReach,
) -> Result<SignedIn, DomainError> {
    let token = tokens.new_token()?.reaching(reach);
    let now = clock.now();
    sessions.create(&token, user.id, now, now + SESSION_TTL).await?;
    Ok(SignedIn { user, token })
}
