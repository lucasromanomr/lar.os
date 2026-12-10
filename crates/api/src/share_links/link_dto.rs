use lar_application::share_links::ListedShareLink;
use serde::Serialize;
use ts_rs::TS;

use crate::files::rfc3339;

/// A saved link as the owner sees it. The URL is not here: only its hash is
/// stored, so it is shown once, when the link is created.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ShareLinkDto {
    #[ts(type = "number")]
    pub id: i64,
    /// Relative to the files root.
    pub path: String,
    pub name: String,
    pub is_folder: bool,
    /// RFC 3339, UTC.
    pub created_at: String,
    /// RFC 3339, UTC; `null` never expires.
    pub expires_at: Option<String>,
    /// `null` is unlimited.
    pub max_downloads: Option<u32>,
    pub downloads: u32,
    pub has_password: bool,
    /// Not expired and with downloads left.
    pub active: bool,
}

impl From<ListedShareLink> for ShareLinkDto {
    fn from(l: ListedShareLink) -> Self {
        let link = l.link;
        Self {
            id: link.id,
            name: link.path.name().unwrap_or_default().to_owned(),
            path: link.path.to_string(),
            is_folder: link.is_folder,
            created_at: rfc3339(link.created_at),
            expires_at: link.expires_at.map(rfc3339),
            max_downloads: link.max_downloads,
            downloads: link.downloads,
            has_password: link.has_password(),
            active: l.active,
        }
    }
}
