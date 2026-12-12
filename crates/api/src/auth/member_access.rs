//! What a member (a user who is not an administrator) may call. Deny by default: a new
//! route is for administrators until it is listed here.

use axum::extract::Request;
use axum::http::Method;
use axum::middleware::Next;
use axum::response::Response;
use lar_domain::DomainError;
use lar_domain::auth::User;

use crate::error::ApiError;

/// Paths a member may read: what the desktop needs to show itself.
const READABLE: &[&str] = &[
    "/api/v1/system/summary",
    "/api/v1/system/metrics",
    "/api/v1/system/stream",
    "/api/v1/settings",
    "/api/v1/settings/wallpaper",
    "/api/v1/desktop/layout",
    "/api/v1/links",
    "/api/v1/apps",
    "/api/v1/apps/usage",
    "/api/v1/app-access/usage/mine",
];

/// Whether a member may make this request.
pub fn member_may(method: &Method, path: &str) -> bool {
    let path = path.strip_suffix('/').unwrap_or(path);
    // Their own account, fully.
    if path == "/api/v1/account" || path.starts_with("/api/v1/account/") {
        return true;
    }
    // Files, where the files feature roots them at their own home folder; the search index
    // covers the whole files root and is the administrators' to switch.
    let index = path == "/api/v1/files/index" || path.starts_with("/api/v1/files/index/");
    if !index && (path == "/api/v1/files" || path.starts_with("/api/v1/files/")) {
        return true;
    }
    if method != Method::GET && method != Method::HEAD {
        return false;
    }
    READABLE.contains(&path) || is_link_icon(path)
}

/// `/api/v1/links/{id}/icon`: the picture of a shortcut on the desktop.
fn is_link_icon(path: &str) -> bool {
    path.strip_prefix("/api/v1/links/")
        .and_then(|rest| rest.strip_suffix("/icon"))
        .is_some_and(|id| !id.is_empty() && !id.contains('/'))
}

/// Middleware behind the session check: administrators pass, members only where
/// [`member_may`] allows, others get `403 forbidden`.
pub async fn limit_members(req: Request, next: Next) -> Result<Response, ApiError> {
    let allowed = match req.extensions().get::<User>() {
        Some(user) => user.role.is_admin() || member_may(req.method(), req.uri().path()),
        None => false,
    };
    if !allowed {
        return Err(DomainError::Forbidden.into());
    }
    Ok(next.run(req).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn members_read_the_desktop_and_own_their_account() {
        assert!(member_may(&Method::GET, "/api/v1/settings"));
        assert!(member_may(&Method::GET, "/api/v1/apps/"));
        assert!(member_may(&Method::GET, "/api/v1/links/7/icon"));
        assert!(member_may(&Method::PATCH, "/api/v1/account/profile"));
        assert!(member_may(&Method::DELETE, "/api/v1/account/sessions/3"));
        assert!(member_may(&Method::POST, "/api/v1/account/two-factor/setup"));
        assert!(member_may(&Method::POST, "/api/v1/files/upload"));
        assert!(member_may(&Method::DELETE, "/api/v1/files/trash/4"));
    }

    #[test]
    fn members_change_nothing_else_and_read_no_secrets() {
        assert!(!member_may(&Method::PATCH, "/api/v1/settings"));
        assert!(!member_may(&Method::PUT, "/api/v1/desktop/layout"));
        assert!(!member_may(&Method::POST, "/api/v1/apps/jellyfin/stop"));
        assert!(!member_may(&Method::GET, "/api/v1/apps/jellyfin/logs"));
        assert!(!member_may(&Method::GET, "/api/v1/users"));
        assert!(!member_may(&Method::GET, "/api/v1/terminal/ws"));
        assert!(member_may(&Method::GET, "/api/v1/app-access/usage/mine"));
        assert!(!member_may(&Method::GET, "/api/v1/app-access/usage"));
        assert!(!member_may(&Method::GET, "/api/v1/app-access/groups"));
        assert!(!member_may(&Method::PUT, "/api/v1/app-access/usage/2"));
        assert!(!member_may(&Method::GET, "/api/v1/filesystem"));
        assert!(!member_may(&Method::GET, "/api/v1/media/video"));
        assert!(!member_may(&Method::GET, "/api/v1/links/7/icon/x"));
        assert!(!member_may(&Method::GET, "/api/v1/accounts"));
        assert!(!member_may(&Method::DELETE, "/api/v1/two-factor/users/2"));
        assert!(!member_may(&Method::GET, "/api/v1/files/index"));
        assert!(!member_may(&Method::POST, "/api/v1/files/index/refresh"));
    }
}
