mod get;
mod get_wallpaper;
mod update;
mod upload_wallpaper;

use axum::Router;
use axum::handler::Handler;
use axum::routing::get;
use lar_application::settings::{GetSettings, GetWallpaper, UpdateSettings, UploadWallpaper};
use lar_domain::DomainError;
use lar_domain::settings::{MAX_WALLPAPER_BYTES, Settings, Wallpaper};
use serde::{Deserialize, Serialize};
use tower_http::limit::RequestBodyLimitLayer;
use ts_rs::TS;

pub use update::SettingsPatchDto;

/// Use cases of the settings feature.
#[derive(Debug, Clone)]
pub struct SettingsState {
    pub get: GetSettings,
    pub update: UpdateSettings,
    pub upload_wallpaper: UploadWallpaper,
    pub get_wallpaper: GetWallpaper,
}

/// Routes under `/api/v1/settings`.
pub fn routes(state: SettingsState) -> Router {
    // A declared length over the limit gets 413 before any byte is read; a body
    // without a length is cut at the limit while it streams.
    let upload_limit = RequestBodyLimitLayer::new(usize::try_from(MAX_WALLPAPER_BYTES).unwrap_or(usize::MAX));
    Router::new()
        .route("/", get(get::handle).patch(update::handle))
        .route(
            "/wallpaper",
            get(get_wallpaper::handle).put(upload_wallpaper::handle.layer(upload_limit)),
        )
        .with_state(state)
}

/// Every setting, as `GET /api/v1/settings` and the other settings routes return them.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsDto {
    pub name: String,
    #[ts(as = "LanguageDto")]
    pub language: String,
    #[ts(as = "ThemeDto")]
    pub theme: String,
    #[ts(as = "AccentDto")]
    pub accent: String,
    pub wallpaper: WallpaperDto,
    /// IANA name, such as `America/Sao_Paulo`.
    pub timezone: String,
    #[ts(as = "UpdateChannelDto")]
    pub update_channel: String,
    /// Install new versions on their own between 03:00 and 05:00.
    pub auto_install_updates: bool,
    pub reduce_transparency: bool,
    pub dock_magnification: bool,
}

impl From<Settings> for SettingsDto {
    fn from(s: Settings) -> Self {
        Self {
            name: s.name.to_string(),
            language: s.language.as_str().to_owned(),
            theme: s.theme.as_str().to_owned(),
            accent: s.accent.as_str().to_owned(),
            wallpaper: s.wallpaper.into(),
            timezone: s.timezone.to_string(),
            update_channel: s.update_channel.as_str().to_owned(),
            auto_install_updates: s.auto_install_updates,
            reduce_transparency: s.reduce_transparency,
            dock_magnification: s.dock_magnification,
        }
    }
}

// The fixed word lists, named for the web UI. Only types: the words travel as
// strings and the domain checks them, so a bad word is a 400 with a clear message.
#[derive(Debug, TS)]
#[ts(export, type = "\"pt-BR\" | \"en\"")]
pub struct LanguageDto;
#[derive(Debug, TS)]
#[ts(export, type = "\"auto\" | \"light\" | \"dark\"")]
pub struct ThemeDto;
#[derive(Debug, TS)]
#[ts(
    export,
    type = "\"blue\" | \"purple\" | \"pink\" | \"red\" | \"orange\" | \"yellow\" | \"green\" | \"graphite\""
)]
pub struct AccentDto;
#[derive(Debug, TS)]
#[ts(export, type = "\"stable\" | \"beta\"")]
pub struct UpdateChannelDto;

/// A built-in wallpaper by id, or the uploaded one (served by `GET /api/v1/settings/wallpaper`).
#[derive(Debug, Clone, Serialize, Deserialize, TS)]
#[serde(tag = "kind", rename_all = "camelCase")]
#[ts(export)]
pub enum WallpaperDto {
    Builtin { id: String },
    Custom,
}

impl From<Wallpaper> for WallpaperDto {
    fn from(w: Wallpaper) -> Self {
        match w {
            Wallpaper::Builtin(id) => Self::Builtin { id },
            Wallpaper::Custom => Self::Custom,
        }
    }
}

impl TryFrom<WallpaperDto> for Wallpaper {
    type Error = DomainError;

    fn try_from(dto: WallpaperDto) -> Result<Self, DomainError> {
        match dto {
            WallpaperDto::Builtin { id } => Wallpaper::builtin(&id),
            WallpaperDto::Custom => Ok(Wallpaper::Custom),
        }
    }
}
