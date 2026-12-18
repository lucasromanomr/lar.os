//! `/api/v1/account/api-tokens`: one's own personal API tokens, and the two layers that let
//! a token stand in for a session ([`accept_tokens`]) and keep it within its grant
//! ([`limit_tokens`]). See `docs/features/api-tokens.md`.

mod access;
mod bearer;
mod create;
mod list;
mod options;
mod revoke;

use axum::Router;
use axum::routing::{delete, get};
use lar_application::api_tokens::{
    AuthenticateApiToken, CreateApiToken, ListApiTokens, RevokeApiToken, SetApiTokenOptions,
};
use lar_domain::api_tokens::{ApiToken, ApiTokenScope};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

pub use access::{limit_tokens, token_may};
pub use bearer::accept_tokens;
pub use create::{CreateApiTokenDto, CreatedApiTokenDto};
pub use options::ApiTokenOptionsDto;

/// Where [`routes`] are mounted. Under `/account`, so members manage their own tokens too
/// and no token can reach them (see [`token_may`]).
pub const PREFIX: &str = "/api/v1/account/api-tokens";

/// Use cases of the API tokens feature.
#[derive(Debug, Clone)]
pub struct ApiTokensState {
    pub list: ListApiTokens,
    pub create: CreateApiToken,
    pub revoke: RevokeApiToken,
    pub set_options: SetApiTokenOptions,
    pub authenticate: AuthenticateApiToken,
}

/// Routes under [`PREFIX`]; they need a browser session.
pub fn routes(state: ApiTokensState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/{id}", delete(revoke::handle).patch(options::handle))
        .with_state(state)
}

/// A token's scope on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum ApiTokenScopeDto {
    /// Reads only.
    Read,
    /// Reads and changes.
    Act,
}

impl From<ApiTokenScope> for ApiTokenScopeDto {
    fn from(scope: ApiTokenScope) -> Self {
        match scope {
            ApiTokenScope::Read => Self::Read,
            ApiTokenScope::Act => Self::Act,
        }
    }
}

impl From<ApiTokenScopeDto> for ApiTokenScope {
    fn from(scope: ApiTokenScopeDto) -> Self {
        match scope {
            ApiTokenScopeDto::Read => Self::Read,
            ApiTokenScopeDto::Act => Self::Act,
        }
    }
}

/// One of the signed-in user's tokens. The secret is never part of it.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ApiTokenDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    pub scope: ApiTokenScopeDto,
    /// Changes are only described, never made (dry run).
    pub simulate: bool,
    /// Every change waits for approval, not only the sensitive ones.
    pub confirm_all: bool,
    /// Sensitive changes need no approval (`confirm_all` wins over it).
    pub skip_approval: bool,
    /// Last four characters of the secret.
    pub hint: String,
    pub created_at: String,
    /// `null`: lasts until revoked.
    pub expires_at: Option<String>,
    pub last_used_at: Option<String>,
}

impl From<ApiToken> for ApiTokenDto {
    fn from(t: ApiToken) -> Self {
        use crate::account::rfc3339;
        Self {
            id: t.id,
            name: t.name.as_str().to_owned(),
            scope: t.scope.into(),
            simulate: t.options.simulate,
            confirm_all: t.options.confirm_all,
            skip_approval: t.options.skip_approval,
            hint: t.hint,
            created_at: rfc3339(t.created_at),
            expires_at: t.expires_at.map(rfc3339),
            last_used_at: t.last_used_at.map(rfc3339),
        }
    }
}
