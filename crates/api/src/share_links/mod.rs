//! Share links over HTTP.
//!
//! Two routers: [`routes`] for the owner under `/api/v1/share-links` (behind the
//! session guard) and [`public_routes`] for visitors under
//! [`PUBLIC_PREFIX`]`/{token}`, outside `/api/v1` so that prefix stays fully
//! protected. The web page for visitors lives at `/s/{token}` in the UI.

mod create;
mod delete;
mod grant_cookie;
mod link_dto;
mod list;
mod public_download;
mod public_list;
mod public_open;
mod public_unlock;

use axum::Router;
use axum::http::{HeaderValue, StatusCode, header};
use axum::middleware::map_response;
use axum::response::Response;
use axum::routing::{delete, get, post};
use lar_application::share_links::{
    CreateShareLink, DeleteShareLink, DownloadShared, ListShareLinks, ListSharedFolder, OpenShare,
    UnlockShare,
};

pub use create::{CreateShareLinkDto, CreatedShareLinkDto};
pub use link_dto::ShareLinkDto;
pub use public_open::{SharedEntryDto, SharedItemDto};
pub use public_unlock::UnlockDto;

/// Where the public API is mounted; the unlock cookie's path starts with it.
pub const PUBLIC_PREFIX: &str = "/api/public/share";
/// Where the visitor's web page lives; the create answer builds `urlPath` from it.
pub const PAGE_PREFIX: &str = "/s";

/// Use cases of the share-links feature, the owner's and the public ones.
#[derive(Debug, Clone)]
pub struct ShareLinksState {
    pub create: CreateShareLink,
    pub list: ListShareLinks,
    pub delete: DeleteShareLink,
    pub open: OpenShare,
    pub unlock: UnlockShare,
    pub list_folder: ListSharedFolder,
    pub download: DownloadShared,
}

/// Routes under `/api/v1/share-links` (session required).
pub fn routes(state: ShareLinksState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/{id}", delete(delete::handle))
        .with_state(state)
}

/// Routes under [`PUBLIC_PREFIX`], reachable without a session.
pub fn public_routes(state: ShareLinksState) -> Router {
    Router::new()
        .route("/{token}", get(public_open::handle))
        .route("/{token}/unlock", post(public_unlock::handle))
        .route("/{token}/list", get(public_list::handle))
        // Axum would answer HEAD by running the GET handler, which counts a download.
        .route(
            "/{token}/download",
            get(public_download::handle).head(|| async { StatusCode::METHOD_NOT_ALLOWED }),
        )
        .with_state(state)
        .layer(map_response(public_headers))
}

/// The token is in the URL: never cache, never leak it through `Referer`, never index.
async fn public_headers(mut res: Response) -> Response {
    let h = res.headers_mut();
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(header::REFERRER_POLICY, HeaderValue::from_static("no-referrer"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    h.insert("x-robots-tag", HeaderValue::from_static("noindex, nofollow"));
    res
}
