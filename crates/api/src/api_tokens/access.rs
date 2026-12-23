//! What a request made with an API token may reach, on top of its owner's role. A token
//! never manages accounts or tokens (no way to mint itself a longer-lived or wider one),
//! never opens a root shell or a VM console, never wipes the server or swaps its whole
//! settings; a read token only reads.

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use lar_domain::DomainError;
use lar_domain::api_tokens::ApiTokenGrant;

use crate::error::ApiError;

/// Areas closed to tokens, whatever their scope.
const CLOSED: &[&str] = &[
    "/api/v1/account",
    "/api/v1/users",
    "/api/v1/two-factor",
    "/api/v1/terminal",
    "/api/v1/cloudflare/oauth",
    "/api/v1/cloudflare/app-addresses",
    "/api/v1/factory-reset",
    // Export hands out every password hash and key; import replaces every account.
    "/api/v1/settings-transfer",
    "/api/v1/backups/recovery",
];

/// Areas a token reaches only for reading, whatever its scope. A VM console is a
/// WebSocket opened with GET that then types into the machine, so it is never a read.
fn interactive(path: &str) -> bool {
    path.strip_prefix("/api/v1/vms/")
        .is_some_and(|rest| rest.ends_with("/console") && rest.matches('/').count() == 1)
}

/// Whether a token with `grant` may make this request. `Err` carries the rule it breaks.
pub fn token_may(grant: ApiTokenGrant, method: &Method, path: &str) -> Result<(), DomainError> {
    let closed = CLOSED
        .iter()
        .any(|area| path == *area || path.strip_prefix(area).is_some_and(|rest| rest.starts_with('/')));
    if closed || interactive(path) {
        return Err(DomainError::forbidden_rule(
            "api_token_area_closed",
            "API tokens cannot reach accounts, tokens, the terminal, VM consoles, factory reset, settings transfer, backup recovery or Cloudflare sign-in or app addresses",
        ));
    }
    let writes = method != Method::GET && method != Method::HEAD;
    if !grant.scope.allows(writes) {
        return Err(DomainError::forbidden_rule(
            "api_token_read_only",
            "this API token can only read; make one that can act",
        ));
    }
    Ok(())
}

/// Middleware behind the session check: requests made with a token stay within
/// [`token_may`]; browser sessions pass untouched.
pub async fn limit_tokens(req: Request, next: Next) -> Result<Response, ApiError> {
    if let Some(grant) = req.extensions().get::<ApiTokenGrant>() {
        token_may(*grant, req.method(), req.uri().path())?;
    }
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use lar_domain::api_tokens::ApiTokenScope;

    use super::*;

    fn grant(scope: ApiTokenScope) -> ApiTokenGrant {
        ApiTokenGrant {
            token_id: 1,
            scope,
            options: Default::default(),
        }
    }

    #[test]
    fn read_tokens_only_read() {
        let read = grant(ApiTokenScope::Read);
        assert!(token_may(read, &Method::GET, "/api/v1/apps").is_ok());
        let err = token_may(read, &Method::POST, "/api/v1/apps/jellyfin/stop").unwrap_err();
        assert_eq!(err.code(), Some("api_token_read_only"));
        assert!(
            token_may(
                grant(ApiTokenScope::Act),
                &Method::POST,
                "/api/v1/apps/jellyfin/stop"
            )
            .is_ok()
        );
    }

    #[test]
    fn no_token_reaches_accounts_tokens_or_the_shell() {
        let act = grant(ApiTokenScope::Act);
        for path in [
            "/api/v1/account/api-tokens",
            "/api/v1/account",
            "/api/v1/users/2",
            "/api/v1/two-factor/users",
            "/api/v1/terminal/ws",
            "/api/v1/factory-reset",
            "/api/v1/settings-transfer/export",
            "/api/v1/backups/recovery/snapshots",
            "/api/v1/vms/win/console",
        ] {
            let err = token_may(act, &Method::GET, path).unwrap_err();
            assert_eq!(err.code(), Some("api_token_area_closed"), "{path}");
        }
        assert!(token_may(act, &Method::GET, "/api/v1/accounts-report").is_ok());
        assert!(token_may(act, &Method::GET, "/api/v1/vms").is_ok());
        assert!(token_may(act, &Method::GET, "/api/v1/vms/console").is_ok());
    }
}
