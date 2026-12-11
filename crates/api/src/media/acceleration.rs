use axum::Json;
use axum::extract::State;
use lar_domain::media::Acceleration;
use serde::Serialize;
use ts_rs::TS;

use super::MediaState;

/// What video conversions run on, for decoding the source and encoding the output.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct AccelerationDto {
    /// `software`, `cuda`, `vaapi` or `drm` (Raspberry Pi 5 HEVC).
    pub decoder: String,
    /// Decoding runs on a GPU or video engine instead of the CPU.
    pub hardware_decode: bool,
    /// `software`, `vaapi`, `nvenc` or `v4l2m2m`.
    pub encoder: String,
    /// Encoding runs on a GPU or video engine instead of the CPU.
    pub hardware_encode: bool,
}

impl From<Acceleration> for AccelerationDto {
    fn from(acc: Acceleration) -> Self {
        Self {
            decoder: acc.decoder.as_str().to_owned(),
            hardware_decode: acc.decoder.is_hardware(),
            encoder: acc.encoder.as_str().to_owned(),
            hardware_encode: acc.encoder.is_hardware(),
        }
    }
}

/// `GET /api/v1/media/acceleration`: what conversions run on, for Settings > Files.
pub async fn handle(State(state): State<MediaState>) -> Json<AccelerationDto> {
    Json(state.acceleration.execute().await.into())
}
