//! Routes under `/api/v1/links`: link shortcuts on the desktop and home screen.

mod add;
mod list;
mod remove;
mod update;

use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{get, put};
use lar_application::links::{AddLink, ListLinks, RemoveLink, UpdateLink};
use lar_domain::DomainError;
use lar_domain::links::{Link, LinkTitle, LinkUrl, NewLink};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

/// Use cases of the links feature.
#[derive(Debug, Clone)]
pub struct LinksState {
    pub list: ListLinks,
    pub add: AddLink,
    pub update: UpdateLink,
    pub remove: RemoveLink,
}

/// Routes under `/api/v1/links`.
pub fn routes(state: LinksState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(add::handle))
        .route("/{id}", put(update::handle).delete(remove::handle))
        .with_state(state)
}

/// Body of `POST /api/v1/links` and `PUT /api/v1/links/{id}`.
#[derive(Debug, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkInputDto {
    /// 1 to 40 characters.
    pub title: String,
    /// `http://` or `https://`, without a user name or password.
    pub url: String,
}

impl TryFrom<LinkInputDto> for NewLink {
    type Error = DomainError;

    fn try_from(dto: LinkInputDto) -> Result<Self, DomainError> {
        Ok(Self {
            title: LinkTitle::parse(&dto.title)?,
            url: LinkUrl::parse(&dto.url)?,
        })
    }
}

/// One link shortcut.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LinkDto {
    #[ts(type = "number")]
    pub id: i64,
    pub title: String,
    pub url: String,
    /// RFC 3339, UTC.
    pub created_at: String,
}

impl From<Link> for LinkDto {
    fn from(l: Link) -> Self {
        Self {
            id: l.id,
            title: l.title.to_string(),
            url: l.url.to_string(),
            created_at: rfc3339(l.created_at),
        }
    }
}

/// Whole seconds in UTC; times before 1970 clamp to the epoch.
fn rfc3339(t: SystemTime) -> String {
    let secs = t
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(0));
    OffsetDateTime::from_unix_timestamp(secs)
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_else(|_| "1970-01-01T00:00:00Z".to_owned())
}
