use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use lar_domain::DomainError;

use super::{AuthState, cookie};
use crate::error::ApiError;

/// Middleware for every protected route: without a valid session it answers 401.
/// On success the signed-in `lar_domain::auth::User` goes into the request
/// extensions, so handlers can take `Extension<User>`.
pub async fn require_session(
    State(state): State<AuthState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let token = cookie::read_token(req.headers()).ok_or(DomainError::Unauthorized)?;
    let user = state.authenticate.execute(&token).await?;
    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}
