use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use lar_application::share_links::ListedShareLink;
use lar_domain::share_links::ShareLinkInput;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{PAGE_PREFIX, ShareLinkDto, ShareLinksState};
use crate::error::ApiError;

/// Body of `POST /api/v1/share-links`.
#[derive(Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreateShareLinkDto {
    /// Relative to the files root; not the root itself.
    pub path: String,
    /// 1 second to one year; `null` never expires.
    #[ts(optional, type = "number | null")]
    pub expires_in_seconds: Option<u64>,
    /// At least 8 characters; `null` for an open link.
    #[ts(optional)]
    pub password: Option<String>,
    /// 1 to 1,000,000; `null` is unlimited.
    #[ts(optional)]
    pub max_downloads: Option<u32>,
}

impl std::fmt::Debug for CreateShareLinkDto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateShareLinkDto")
            .field("path", &self.path)
            .finish_non_exhaustive()
    }
}

/// Answer of `POST /api/v1/share-links`: the only time the token is shown.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct CreatedShareLinkDto {
    pub link: ShareLinkDto,
    pub token: String,
    /// Path of the visitor's page on this server: `/s/<token>`.
    pub url_path: String,
}

pub async fn handle(
    State(state): State<ShareLinksState>,
    Json(body): Json<CreateShareLinkDto>,
) -> Result<(StatusCode, Json<CreatedShareLinkDto>), ApiError> {
    let input = ShareLinkInput {
        path: body.path,
        expires_in_seconds: body.expires_in_seconds,
        password: body.password,
        max_downloads: body.max_downloads,
    };
    let created = state.create.execute(input).await?;
    let token = created.token.to_text();
    let link = ListedShareLink {
        link: created.link,
        active: true,
    };
    Ok((
        StatusCode::CREATED,
        Json(CreatedShareLinkDto {
            link: link.into(),
            url_path: format!("{PAGE_PREFIX}/{token}"),
            token,
        }),
    ))
}
