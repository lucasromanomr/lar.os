//! The layer that holds a token's changes for approval, or only describes them.

use axum::Json;
use axum::body::{Body, to_bytes};
use axum::extract::{Request, State};
use axum::http::Method;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use lar_domain::DomainError;
use lar_domain::api_tokens::ApiTokenGrant;
use lar_domain::approvals::{HeldAction, UseOutcome};
use lar_domain::auth::User;
use serde::Serialize;
use ts_rs::TS;

use super::{ApprovalsState, sensitive};
use crate::error::ApiError;

/// Header a token repeats a held request with, carrying the approval id.
pub const APPROVAL_HEADER: &str = "x-lar-approval";

/// Answer to a change made with a token in simulation: what would have happened.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SimulatedDto {
    /// Always `true`: nothing was changed.
    pub simulated: bool,
    pub method: String,
    pub path: String,
    pub body: Option<String>,
    /// Whether, outside simulation, the owner would have to allow it first.
    pub needs_approval: bool,
}

/// Middleware inside the token limits: browser sessions and reads pass untouched; a
/// token's change is described (simulation), held until allowed (sensitive, unless the
/// owner lets this token skip that, or every change for a token that asks first) or let
/// through.
pub async fn hold_sensitive(
    State(state): State<ApprovalsState>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    let Some(grant) = req.extensions().get::<ApiTokenGrant>().copied() else {
        return Ok(next.run(req).await);
    };
    let method = req.method().clone();
    if method == Method::GET || method == Method::HEAD {
        return Ok(next.run(req).await);
    }
    let sensitive = sensitive(&method, req.uri().path());
    let needs_approval = grant.options.confirm_all || (!grant.options.skip_approval && sensitive);
    if !grant.options.simulate && !needs_approval {
        return Ok(next.run(req).await);
    }
    let user_id = req
        .extensions()
        .get::<User>()
        .map(|u| u.id)
        .ok_or(DomainError::Unauthorized)?;
    let target = req
        .uri()
        .path_and_query()
        .map_or_else(|| req.uri().path().to_owned(), |p| p.as_str().to_owned());
    let (parts, body) = req.into_parts();
    let bytes = to_bytes(body, HeldAction::MAX_BODY).await.map_err(|_| {
        DomainError::forbidden_rule(
            "approval_body_too_large",
            "this change is too large to hold for approval; make it on the LarOS screen",
        )
    })?;
    let action = HeldAction::new(method.as_str(), &target, &bytes);
    if grant.options.simulate {
        return Ok(Json(simulated(action, needs_approval)).into_response());
    }
    if !action.is_previewable(sensitive) {
        return Err(DomainError::forbidden_rule(
            "approval_not_previewable",
            "This request cannot be previewed for approval. Resend plain YAML or JSON without anchors, aliases, tags, inline content, block scalars or multi-line secret values, or ask the owner to make the change on the LarOS screen.",
        ).into());
    }
    let id = parts
        .headers
        .get(APPROVAL_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.trim().parse::<i64>().ok());
    let Some(id) = id else {
        let held = state.hold.execute(user_id, grant.token_id, &action).await?;
        return Err(pending(held.id).into());
    };
    match state.use_approval.execute(id, grant.token_id, &action).await? {
        UseOutcome::Go => Ok(next.run(Request::from_parts(parts, Body::from(bytes))).await),
        UseOutcome::Pending => Err(pending(id).into()),
        UseOutcome::Denied => Err(DomainError::forbidden_rule(
            "approval_denied",
            "the owner denied this change; do not try it again",
        )
        .with("id", id)
        .into()),
        UseOutcome::Invalid => Err(DomainError::forbidden_rule(
            "approval_invalid",
            "this approval id does not fit this request, was already used or expired; send the request again without it to ask anew",
        )
        .with("id", id)
        .into()),
    }
}

fn pending(id: i64) -> DomainError {
    DomainError::forbidden_rule(
        "approval_pending",
        "this change waits for the owner to allow it on the LarOS screen (10 minutes); then send the same request again with the approval id",
    )
    .with("id", id)
}

fn simulated(action: HeldAction, needs_approval: bool) -> SimulatedDto {
    SimulatedDto {
        simulated: true,
        method: action.method,
        path: action.path,
        body: action.body,
        needs_approval,
    }
}
