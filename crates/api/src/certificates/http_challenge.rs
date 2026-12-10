//! Public HTTP-01 answers for Let's Encrypt.

use axum::extract::{Path, State};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use lar_application::certificates::AnswerHttpChallenge;

/// `GET /.well-known/acme-challenge/{token}`: public, because Let's Encrypt
/// fetches it without a session. Only tokens of a running order answer.
pub async fn handle(State(answer): State<AnswerHttpChallenge>, Path(token): Path<String>) -> Response {
    match answer.execute(&token) {
        Some(proof) => ([(header::CONTENT_TYPE, "text/plain")], proof).into_response(),
        None => StatusCode::NOT_FOUND.into_response(),
    }
}
