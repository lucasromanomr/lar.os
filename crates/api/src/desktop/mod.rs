//! Routes under `/api/v1/desktop`: where the user placed each desktop icon.

mod get_layout;
mod put_layout;

use axum::Router;
use axum::routing::get;
use lar_application::desktop::{GetDesktopLayout, SaveDesktopLayout};
use lar_domain::DomainError;
use lar_domain::desktop::{DesktopItem, DesktopItemId, DesktopLayout};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Use cases of the desktop feature.
#[derive(Debug, Clone)]
pub struct DesktopState {
    pub get: GetDesktopLayout,
    pub save: SaveDesktopLayout,
}

/// Routes under `/api/v1/desktop`.
pub fn routes(state: DesktopState) -> Router {
    Router::new()
        .route("/layout", get(get_layout::handle).put(put_layout::handle))
        .with_state(state)
}

/// One icon's place, in CSS pixels from the desktop's top-left corner.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesktopItemDto {
    /// Such as `app:jellyfin`: 1 to 96 letters, digits or `-_:.`.
    pub id: String,
    pub x: u32,
    pub y: u32,
}

/// Body of `GET` and `PUT /api/v1/desktop/layout`.
#[derive(Debug, Serialize, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct DesktopLayoutDto {
    pub items: Vec<DesktopItemDto>,
}

impl From<DesktopLayout> for DesktopLayoutDto {
    fn from(layout: DesktopLayout) -> Self {
        Self {
            items: layout
                .into_items()
                .into_iter()
                .map(|item| DesktopItemDto {
                    id: item.id.to_string(),
                    x: item.x,
                    y: item.y,
                })
                .collect(),
        }
    }
}

impl TryFrom<DesktopLayoutDto> for DesktopLayout {
    type Error = DomainError;

    fn try_from(dto: DesktopLayoutDto) -> Result<Self, DomainError> {
        let items = dto
            .items
            .into_iter()
            .map(|item| DesktopItem::new(DesktopItemId::parse(&item.id)?, item.x, item.y))
            .collect::<Result<_, _>>()?;
        DesktopLayout::new(items)
    }
}
