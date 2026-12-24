use std::net::SocketAddr;

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::extract::{ConnectInfo, State};
use axum::http::HeaderMap;
use axum::response::IntoResponse;

use lar_application::auth::LoginOutcome;

use super::{AuthState, AuthUserDto, CredentialsDto, cookie};
use crate::error::ApiError;
use crate::two_factor::{LoginReplyDto, SecondFactorChallengeDto};

/// `POST /api/v1/auth/login`. Needs the server to provide `ConnectInfo<SocketAddr>`.
pub async fn handle(
    State(state): State<AuthState>,
    // The visitor's address: the gateway puts the one Cloudflare reports here when the request
    // came through the connector. Behind any other proxy, clients share the proxy's limit.
    ConnectInfo(peer): ConnectInfo<SocketAddr>,
    cookie::Reach(reach): cookie::Reach,
    headers: HeaderMap,
    body: Result<Json<CredentialsDto>, JsonRejection>,
) -> Result<impl IntoResponse, ApiError> {
    let Json(body) = body?;
    let outcome = state
        .login
        .execute(&body.username, &body.password, peer.ip(), reach)
        .await?;
    Ok(match outcome {
        LoginOutcome::SignedIn(signed_in) => (
            cookie::session(&signed_in.token, &headers),
            Json(LoginReplyDto::SignedIn(AuthUserDto::from(signed_in.user))),
        )
            .into_response(),
        LoginOutcome::SecondFactor { challenge } => {
            Json(LoginReplyDto::SecondFactor(SecondFactorChallengeDto {
                challenge,
            }))
            .into_response()
        }
    })
}
