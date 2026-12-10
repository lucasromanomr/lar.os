use std::error::Error;
use std::io;

use axum::Json;
use axum::body::Body;
use axum::extract::State;
use futures_util::TryStreamExt;
use http_body_util::LengthLimitError;
use lar_domain::files::ByteStream;

use super::{SettingsDto, SettingsState};
use crate::error::ApiError;

/// `PUT /api/v1/settings/wallpaper`; the body is the raw image (JPEG, PNG or WebP, up to 20 MB).
/// Selects it as the wallpaper and answers with every setting.
pub async fn handle(State(state): State<SettingsState>, body: Body) -> Result<Json<SettingsDto>, ApiError> {
    let stream = ByteStream::new(body.into_data_stream().map_err(body_error));
    Ok(Json(state.upload_wallpaper.execute(stream).await?.into()))
}

/// A body cut by the size limit reads as `FileTooLarge`, so the use case can say so.
fn body_error(e: axum::Error) -> io::Error {
    let inner = e.into_inner();
    let mut source: Option<&(dyn Error + 'static)> = Some(&*inner);
    while let Some(err) = source {
        if err.is::<LengthLimitError>() {
            return io::Error::new(io::ErrorKind::FileTooLarge, "request body too large");
        }
        source = err.source();
    }
    io::Error::other(inner)
}
