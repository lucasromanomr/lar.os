//! Which files a request reaches. Administrators see the whole files root; a member
//! sees only their own home folder, used as their root (`docs/features/member-home.md`).

use std::fmt;
use std::sync::Arc;

use async_trait::async_trait;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use lar_domain::DomainError;
use lar_domain::auth::User;

use super::FilesState;
use crate::error::ApiError;

/// Builds the files use cases of a member, rooted at their home folder.
#[async_trait]
pub trait HomeFolders: Send + Sync + fmt::Debug {
    /// The use cases for `user`, who is not an administrator.
    async fn files_for(&self, user: &User) -> Result<FilesState, DomainError>;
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
            Some(user) => Ok(Self(homes.files_for(user).await?)),
            // Homes are only set up behind the session check, so no user means no access.
            None => Err(DomainError::Unauthorized.into()),
        }
    }
}
