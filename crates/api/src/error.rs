use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lar_domain::DomainError;
use serde::Serialize;

/// Maps domain errors to HTTP. The only place that knows both.
#[derive(Debug)]
pub struct ApiError(pub DomainError);

/// Error body of every failed request: `{ "error": "...", "code": "not_found" }`.
#[derive(Serialize)]
struct Body {
    error: String,
    code: &'static str,
}

impl From<DomainError> for ApiError {
    fn from(e: DomainError) -> Self {
        Self(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code) = match &self.0 {
            DomainError::Invalid(_) => (StatusCode::BAD_REQUEST, "invalid"),
            DomainError::NotFound(_) => (StatusCode::NOT_FOUND, "not_found"),
            DomainError::Conflict(_) => (StatusCode::CONFLICT, "conflict"),
            DomainError::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized"),
            DomainError::Forbidden => (StatusCode::FORBIDDEN, "forbidden"),
            DomainError::TrialMode => (StatusCode::FORBIDDEN, "trial_mode"),
            DomainError::RateLimited => (StatusCode::TOO_MANY_REQUESTS, "rate_limited"),
            DomainError::Unavailable(_) => (StatusCode::SERVICE_UNAVAILABLE, "unavailable"),
            DomainError::Read { .. } | DomainError::External { .. } => {
                (StatusCode::INTERNAL_SERVER_ERROR, "internal")
            }
        };
        let error = if status == StatusCode::INTERNAL_SERVER_ERROR {
            tracing::error!(error = %self.0, "request failed");
            "something went wrong on the server".to_owned()
        } else {
            self.0.to_string()
        };
        (status, Json(Body { error, code })).into_response()
    }
}
