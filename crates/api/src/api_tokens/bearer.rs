use axum::Router;
use axum::extract::{Request, State};
use axum::http::HeaderMap;
use axum::http::header::AUTHORIZATION;
use axum::middleware::{self, Next};
use axum::response::Response;
use lar_domain::DomainError;
use lar_domain::api_tokens::ApiTokenSecret;

use super::ApiTokensState;
use crate::error::ApiError;

/// Wraps the signed-in routes so `Authorization: Bearer lar_…` works in place of the session
/// cookie. Goes outside `protect`: a valid token puts its owner (`User`) and its
/// `ApiTokenGrant` in the request, and the session check lets the request through.
pub fn accept_tokens(routes: Router, state: ApiTokensState) -> Router {
    routes.route_layer(middleware::from_fn_with_state(state, accept))
}

async fn accept(
    State(state): State<ApiTokensState>,
    mut req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    if let Some(value) = bearer(req.headers()) {
        // A bearer that is not a LarOS token, or a revoked one, is refused outright rather
        // than falling back to the cookie: the caller meant to use it.
        let secret = ApiTokenSecret::parse(value).ok_or(DomainError::Unauthorized)?;
        let (user, grant) = state.authenticate.execute(&secret).await?;
        req.extensions_mut().insert(user);
        req.extensions_mut().insert(grant);
    }
    Ok(next.run(req).await)
}

/// The credentials of an `Authorization: Bearer …` header, if there is one.
fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (kind, rest) = value.split_once(' ')?;
    kind.eq_ignore_ascii_case("bearer").then(|| rest.trim())
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn reads_the_bearer_credentials() {
        let mut headers = HeaderMap::new();
        assert_eq!(bearer(&headers), None);
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Bearer lar_abc "));
        assert_eq!(bearer(&headers), Some("lar_abc"));
        headers.insert(AUTHORIZATION, HeaderValue::from_static("Basic eDp5"));
        assert_eq!(bearer(&headers), None);
    }
}
