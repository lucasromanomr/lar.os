//! Which files a request reaches. Administrators see the whole files root; a member
//! sees only their own home folder, used as their root (`docs/features/member-home.md`),
//! or, with `?space=<id>`, one folder an administrator shared with them
//! (`docs/features/shared-folders.md`).

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use axum::extract::FromRequestParts;
use axum::http::Method;
use axum::http::request::Parts;
use lar_domain::DomainError;
use lar_domain::auth::User;

use super::FilesState;
use crate::error::ApiError;

/// A member's view of the files: the use cases and whether they may change anything.
#[derive(Debug, Clone)]
pub struct MemberFiles {
    pub state: FilesState,
    pub writable: bool,
}

/// Builds the files use cases of a member, rooted at their home folder or a shared folder.
#[async_trait]
pub trait HomeFolders: Send + Sync + fmt::Debug {
    /// The use cases for `user`, who is not an administrator: their home without `space`,
    /// else the shared folder `space` (`NotFound` when it is not shared with them).
    async fn files_for(&self, user: &User, space: Option<i64>) -> Result<MemberFiles, DomainError>;
}

/// The `space` query parameter, if any; a malformed one is refused.
fn space(parts: &Parts) -> Result<Option<i64>, DomainError> {
    let query = parts.uri.query().unwrap_or_default();
    let Some(raw) = query.split('&').find_map(|pair| pair.strip_prefix("space=")) else {
        return Ok(None);
    };
    raw.parse()
        .map(Some)
        .map_err(|_| DomainError::Invalid("space must be a number".into()))
}

/// Requests that change nothing on disk.
fn reads_only(parts: &Parts) -> bool {
    parts.method == Method::GET || parts.method == Method::HEAD
}

/// Shared handle to the home folders, or `None` where every user sees the whole root.
pub type Homes = Option<Arc<dyn HomeFolders>>;

/// Extractor for the files use cases that fit the signed-in user.
#[derive(Debug)]
pub struct Files(pub FilesState);

impl FromRequestParts<FilesState> for Files {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &FilesState) -> Result<Self, Self::Rejection> {
        let Some(homes) = &state.homes else {
            return Ok(Self(state.clone()));
        };
        match parts.extensions.get::<User>() {
            Some(user) if user.role.is_admin() => Ok(Self(state.clone())),
            Some(user) => {
                let view = homes.files_for(user, space(parts)?).await?;
                if !view.writable && !reads_only(parts) {
                    return Err(DomainError::Forbidden.into());
                }
                Ok(Self(view.state))
            }
            // Homes are only set up behind the session check, so no user means no access.
            None => Err(DomainError::Unauthorized.into()),
        }
    }
}
