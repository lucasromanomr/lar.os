//! Administration requires a session. Visitors receive only a single-purpose upload route.
mod create;
mod list;
mod preview;
mod receive;
mod revoke;

use axum::Router;
use axum::http::{HeaderMap, HeaderValue, header};
use axum::middleware::map_response;
use axum::response::Response;
use axum::routing::{delete, get};
use lar_domain::{
    DomainError,
    file_requests::{FileRequest, missing},
    share_links::ShareToken,
};
use serde::Serialize;
use ts_rs::TS;

pub use lar_application::file_requests::FileRequests as FileRequestsState;

/// Owner endpoints under /api/v1/file-requests.
pub fn routes(state: FileRequestsState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/{id}", delete(revoke::handle))
        .with_state(state)
        .layer(map_response(no_cache))
}

/// Unauthenticated route. There is no file reader or folder listing here.
pub fn public_routes(state: FileRequestsState) -> Router {
    Router::new()
        .route("/", get(preview::handle).post(receive::handle))
        .with_state(state)
        .layer(map_response(no_cache))
}

fn token(headers: &HeaderMap) -> Result<ShareToken, DomainError> {
    headers
        .get("x-request-token")
        .and_then(|h| h.to_str().ok())
        .and_then(ShareToken::parse)
        .ok_or_else(missing)
}

async fn no_cache(mut res: Response) -> Response {
    let headers = res.headers_mut();
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    headers.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    res
}

/// Administrator's view. No token or disk identity.
#[derive(Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct FileRequestDto {
    #[ts(type = "number")]
    id: i64,
    folder: String,
    // Unix seconds.
    #[ts(type = "number")]
    expires_at: i64,
    #[ts(type = "number")]
    total: i64,
    #[ts(type = "number")]
    per_file: i64,
    #[ts(type = "number")]
    used: i64,
    #[ts(type = "number")]
    received: i64,
    active: bool,
}

impl From<(FileRequest, bool)> for FileRequestDto {
    fn from((r, active): (FileRequest, bool)) -> Self {
        Self {
            id: r.id,
            folder: r.folder.to_string(),
            expires_at: r.expires_at,
            total: r.total,
            per_file: r.per_file,
            used: r.used,
            received: r.received,
            active,
        }
    }
}

impl std::fmt::Debug for FileRequestDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FileRequestDto")
            .field("id", &self.id)
            .field("active", &self.active)
            .finish_non_exhaustive()
    }
}
