use axum::Json;
use axum::extract::State;
use lar_domain::DomainError;
use lar_domain::settings::{
    Accent, Language, ServerName, SettingsPatch, Theme, Timezone, UpdateChannel, Wallpaper,
};
use serde::Deserialize;
use ts_rs::TS;

use super::{AccentDto, LanguageDto, SettingsDto, SettingsState, ThemeDto, UpdateChannelDto, WallpaperDto};
use crate::error::ApiError;

/// Body of `PATCH /api/v1/settings`: only the fields sent change.
#[derive(Debug, Default, Deserialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct SettingsPatchDto {
    #[ts(optional)]
    pub name: Option<String>,
    #[ts(optional, as = "Option<LanguageDto>")]
    pub language: Option<String>,
    #[ts(optional, as = "Option<ThemeDto>")]
    pub theme: Option<String>,
    #[ts(optional, as = "Option<AccentDto>")]
    pub accent: Option<String>,
    /// `{ "kind": "custom" }` only after an upload.
    #[ts(optional)]
    pub wallpaper: Option<WallpaperDto>,
    #[ts(optional)]
    pub timezone: Option<String>,
    #[ts(optional, as = "Option<UpdateChannelDto>")]
    pub update_channel: Option<String>,
    #[ts(optional)]
    pub auto_install_updates: Option<bool>,
    #[ts(optional)]
    pub reduce_transparency: Option<bool>,
    #[ts(optional)]
    pub dock_magnification: Option<bool>,
}

impl TryFrom<SettingsPatchDto> for SettingsPatch {
    type Error = DomainError;

    /// Checks every field; the first invalid one fails the whole patch.
    fn try_from(dto: SettingsPatchDto) -> Result<Self, DomainError> {
        Ok(Self {
            name: dto.name.as_deref().map(ServerName::parse).transpose()?,
            language: dto.language.as_deref().map(Language::parse).transpose()?,
            theme: dto.theme.as_deref().map(Theme::parse).transpose()?,
            accent: dto.accent.as_deref().map(Accent::parse).transpose()?,
            wallpaper: dto.wallpaper.map(Wallpaper::try_from).transpose()?,
            timezone: dto.timezone.as_deref().map(Timezone::parse).transpose()?,
            update_channel: dto
                .update_channel
                .as_deref()
                .map(UpdateChannel::parse)
                .transpose()?,
            auto_install_updates: dto.auto_install_updates,
            reduce_transparency: dto.reduce_transparency,
            dock_magnification: dto.dock_magnification,
        })
    }
}

/// `PATCH /api/v1/settings`, answering with every setting after the change.
pub async fn handle(
    State(state): State<SettingsState>,
    Json(dto): Json<SettingsPatchDto>,
) -> Result<Json<SettingsDto>, ApiError> {
    let patch = SettingsPatch::try_from(dto)?;
    // Run to the end even if the client goes away: saving the time zone and
    // applying it to the machine must not be cut in half by a dropped request.
    let update = state.update;
    let saved = tokio::spawn(async move { update.execute(patch).await })
        .await
        .map_err(|e| DomainError::external("settings update", e))??;
    Ok(Json(saved.into()))
}
