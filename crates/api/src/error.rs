use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use lar_domain::DomainError;
use serde::Serialize;

/// Maps domain errors to HTTP. The only place that knows both.
#[derive(Debug)]
pub struct ApiError(pub DomainError);

#[derive(Serialize)]
struct Body {
    error: String,
}

impl From<DomainError> for ApiError {
    fn from(e: DomainError) -> Self {
        Self(e)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let status = match self.0 {
            DomainError::Unavailable(_) => StatusCode::SERVICE_UNAVAILABLE,
            DomainError::Read { .. } => StatusCode::INTERNAL_SERVER_ERROR,
        };
        tracing::warn!(error = %self.0, "request failed");
        (
            status,
            Json(Body {
                error: self.0.to_string(),
            }),
        )
            .into_response()
    }
}
