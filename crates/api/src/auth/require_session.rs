use axum::extract::{Request, State};
use axum::middleware::Next;
use axum::response::Response;
use lar_domain::DomainError;
use lar_domain::auth::User;

use super::{AuthState, cookie};
use crate::error::ApiError;

/// Middleware for every protected route: without a valid session it answers 401.
/// On success the signed-in `lar_domain::auth::User` goes into the request
/// extensions, so handlers can take `Extension<User>`. A request already carrying a `User`
/// was signed in by an API token (`crate::api_tokens::accept_tokens`, the only layer
/// outside this one that sets it) and passes.
pub async fn require_session(
    State(state): State<AuthState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if req.extensions().get::<User>().is_some() {
        return Ok(next.run(req).await);
    }
    let token = cookie::read_token(req.headers(), cookie::Reach::of(req.extensions()))
        .ok_or(DomainError::Unauthorized)?;
    let user = state.authenticate.execute(&token).await?;
    req.extensions_mut().insert(user);
    Ok(next.run(req).await)
}
