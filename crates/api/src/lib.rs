//! Interface layer: turns HTTP into use-case calls and results into JSON.
//!
//! Handlers stay thin: parse, call one use case, map the result. DTOs here are
//! the public contract and never leak domain types to the wire directly.

pub mod account;
pub mod activity;
pub mod api_tokens;
pub mod app_access;
pub mod approvals;
pub mod apps;
pub mod auth;
pub mod automations;
pub mod backups;
pub mod certificates;
pub mod cloud_drives;
pub mod cloudflare;
mod cross_site;
pub mod ddns;
pub mod desktop;
pub mod disks;
pub mod docker_space;
pub mod error;
pub mod factory_reset;
pub mod file_requests;
pub mod files;
pub mod gateway;
pub mod imports;
pub mod links;
pub mod mcp;
pub mod media;
pub mod migration;
pub mod network;
pub mod notifications;
pub mod passkeys;
pub mod power;
pub mod remote_mounts;
pub mod settings;
pub mod settings_transfer;
pub mod share_links;
pub mod shared_folders;
pub mod shares;
pub mod ssh;
mod state;
pub mod store;
pub mod system;
pub mod tailscale;
pub mod terminal;
pub mod trial;
pub mod two_factor;
pub mod updates;
pub mod ups;
pub mod users;
pub mod vms;
pub mod volumes;
pub mod weather;
pub mod wireguard;

use axum::extract::{MatchedPath, Request};
use axum::routing::{any, get};
use axum::{Router, middleware};
use tower_http::trace::TraceLayer;

pub use error::ApiError;
pub use state::AppState;

/// Builds the whole HTTP app. The server crate decides where it listens.
pub fn router(state: AppState) -> Router {
    // Let's Encrypt fetches HTTP-01 proofs without a session.
    let acme_challenges = certificates::challenge_routes(state.certificates.answer_challenge.clone());
    // Everything here needs a signed-in user. Features add their `.nest` lines to this group.
    let routes = Router::new()
        .nest("/api/v1/account", account::routes(state.account.clone()))
        .nest(api_tokens::PREFIX, api_tokens::routes(state.api_tokens.clone()))
        .nest(approvals::PREFIX, approvals::routes(state.approvals.clone()))
        .nest("/api/v1/users", users::routes(state.users))
        .nest("/api/v1/app-access", app_access::routes(state.app_access))
        .nest(
            shared_folders::ACCOUNT_PREFIX,
            shared_folders::routes(state.shared_folders.clone()),
        )
        .nest(
            shared_folders::ADMIN_PREFIX,
            shared_folders::admin_routes(state.shared_folders),
        )
        .nest(
            two_factor::ACCOUNT_PREFIX,
            two_factor::routes(state.two_factor.clone()),
        )
        .nest(
            two_factor::ADMIN_PREFIX,
            two_factor::admin_routes(state.two_factor.clone()),
        )
        .nest(passkeys::ACCOUNT_PREFIX, passkeys::routes(state.passkeys.clone()))
        .nest("/api/v1/system", system::routes(state.system))
        .nest(
            "/api/v1/file-requests",
            file_requests::routes(state.file_requests.clone()),
        )
        .nest("/api/v1/files", files::routes(state.files))
        .nest("/api/v1/media", media::routes(state.media))
        .nest("/api/v1/store", store::routes(state.store))
        .nest(
            "/api/v1/apps",
            apps::routes(state.apps).merge(apps::job_routes(state.app_jobs)),
        )
        .nest("/api/v1/settings", settings::routes(state.settings))
        .nest(
            "/api/v1/settings-transfer",
            settings_transfer::routes(state.settings_transfer),
        )
        .nest("/api/v1/terminal", terminal::routes(state.terminal))
        .nest("/api/v1/gateway", gateway::routes(state.gateway))
        .nest("/api/v1/certificates", certificates::routes(state.certificates))
        .nest("/api/v1/cloudflare", cloudflare::routes(state.cloudflare))
        .nest("/api/v1/tailscale", tailscale::routes(state.tailscale))
        .nest("/api/v1/ddns", ddns::routes(state.ddns))
        .nest("/api/v1/migration", migration::routes(state.migration))
        .nest("/api/v1/disks", disks::routes(state.disks))
        .nest(
            "/api/v1/network",
            network::routes(state.network).merge(network::dns_routes(state.dns)),
        )
        .nest("/api/v1/shares", shares::routes(state.shares))
        .nest("/api/v1/ssh", ssh::routes(state.ssh))
        .nest("/api/v1/wireguard", wireguard::routes(state.wireguard))
        .nest(
            "/api/v1/remote-mounts",
            remote_mounts::routes(state.remote_mounts),
        )
        .nest("/api/v1/cloud-drives", cloud_drives::routes(state.cloud_drives))
        .nest("/api/v1/power", power::routes(state.power))
        .nest(
            "/api/v1/notifications",
            notifications::routes(state.notifications),
        )
        .nest("/api/v1/activity", activity::routes(state.activity.clone()))
        .nest("/api/v1/automations", automations::routes(state.automations))
        .nest("/api/v1/links", links::routes(state.links))
        .nest("/api/v1/desktop", desktop::routes(state.desktop))
        .nest("/api/v1/volumes", volumes::routes(state.volumes))
        .nest("/api/v1/vms", vms::routes(state.vms))
        .nest("/api/v1/docker/space", docker_space::routes(state.docker_space))
        .nest("/api/v1/imports", imports::routes(state.imports))
        .nest("/api/v1/updates", updates::routes(state.updates))
        .nest("/api/v1/ups", ups::routes(state.ups))
        .nest("/api/v1/backups", backups::routes(state.backups))
        .nest("/api/v1/weather", weather::routes(state.weather))
        .nest(
            "/api/v1/factory-reset",
            factory_reset::routes(state.factory_reset),
        )
        .nest(
            "/api/v1/share-links",
            share_links::routes(state.share_links.clone()),
        );
    // Trial mode refuses what would change the machine the previous installation also runs on.
    let routes = if state.trial { trial::guard(routes) } else { routes };
    let routes = account::track_sessions(routes, state.account);
    // A token's sensitive changes wait for its owner; simulated ones are only described.
    let routes = routes.route_layer(middleware::from_fn_with_state(
        state.approvals,
        approvals::hold_sensitive,
    ));
    let routes = activity::record_changes(routes, state.activity);
    // Members reach only their account and what the desktop shows (`auth::member_may`).
    let routes = routes.route_layer(middleware::from_fn(auth::limit_members));
    // Requests made with an API token stay within its scope (`api_tokens::token_may`).
    let routes = routes.route_layer(middleware::from_fn(api_tokens::limit_tokens));
    // `Authorization: Bearer lar_…` stands in for the session cookie.
    let protected = api_tokens::accept_tokens(protect(routes, state.auth.clone()), state.api_tokens.clone());
    // MCP forwards each tool to the routes above with the caller's credentials, so it needs
    // only the sign-in check; every rule applies again on the forwarded call.
    let mcp = mcp::routes(mcp::McpState {
        api: protected.clone(),
    });
    let mcp = protect(Router::new().nest(mcp::PATH, mcp), state.auth.clone());
    let mcp = api_tokens::accept_tokens(mcp, state.api_tokens);

    let app = Router::new()
        .route("/api/health", get(|| async { "ok" }))
        .merge(acme_challenges)
        .nest("/api/v1/auth", auth::routes(state.auth))
        .nest(
            two_factor::PUBLIC_PREFIX,
            two_factor::public_routes(state.two_factor),
        )
        .nest(passkeys::PUBLIC_PREFIX, passkeys::public_routes(state.passkeys))
        .nest(
            "/api/public/file-requests",
            file_requests::public_routes(state.file_requests),
        )
        // Public: visitors of share links have no session (docs/features/share-links.md).
        .nest(
            share_links::PUBLIC_PREFIX,
            share_links::public_routes(state.share_links),
        )
        .merge(protected)
        .merge(mcp);
    // Changes only from pages LarOS served itself (`cross_site::refuse_cross_site`).
    with_api_not_found(app)
        .layer(middleware::from_fn(cross_site::refuse_cross_site))
        .layer(TraceLayer::new_for_http().make_span_with(|request: &Request| {
            // Request targets can carry credentials, even before a route reaches the approval gate.
            let route = request.extensions().get::<MatchedPath>().map(MatchedPath::as_str);
            tracing::debug_span!("request", method = %request.method(), route, version = ?request.version())
        }))
}

/// Unknown paths under `/api` answer a JSON 404, never the web UI's
/// `index.html` the server falls back to for every other path.
fn with_api_not_found(app: Router) -> Router {
    // `{*rest}` needs at least one segment, so `/api` and `/api/` are listed too.
    app.route("/api", any(api_not_found))
        .route("/api/", any(api_not_found))
        .route("/api/{*rest}", any(api_not_found))
}

async fn api_not_found() -> ApiError {
    ApiError(lar_domain::DomainError::NotFound("API route".into()))
}

/// Puts `routes` behind the session check: no valid `lar_session` cookie, 401.
pub fn protect(routes: Router, auth: auth::AuthState) -> Router {
    routes.route_layer(middleware::from_fn_with_state(auth, auth::require_session))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use axum::body::Body;
    use axum::http::{Request, StatusCode};
    use tower::ServiceExt;

    use super::*;

    async fn status(app: Router, uri: &str) -> StatusCode {
        app.oneshot(Request::get(uri).body(Body::empty()).unwrap())
            .await
            .unwrap()
            .status()
    }

    #[tokio::test]
    async fn unknown_api_paths_are_404_not_the_ui() {
        let api = Router::new().nest(
            "/api/v1/system",
            Router::new().route("/summary", get(|| async { "ok" })),
        );
        let app = with_api_not_found(api).fallback(|| async { "index.html" });
        assert_eq!(
            status(app.clone(), "/api/v1/system/summary").await,
            StatusCode::OK
        );
        assert_eq!(
            status(app.clone(), "/api/v1/system/missing").await,
            StatusCode::NOT_FOUND
        );
        for path in ["/api/v2", "/api", "/api/"] {
            assert_eq!(status(app.clone(), path).await, StatusCode::NOT_FOUND, "{path}");
        }
        assert_eq!(status(app, "/files/some/folder").await, StatusCode::OK);
    }
}
