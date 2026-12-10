//! Resumable uploads: `POST /uploads` opens one, `PATCH /uploads/{id}?offset=N` sends a part,
//! `GET /uploads/{id}` says where to resume, `DELETE /uploads/{id}` cancels.

pub mod append;
pub mod cancel;
pub mod start;
pub mod status;

use lar_domain::files::UploadSession;
use serde::Serialize;
use ts_rs::TS;

pub use append::AppendUploadDto;
pub use start::StartUploadRequest;

/// A resumable upload and how much of it the server has.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct UploadSessionDto {
    pub id: String,
    #[ts(type = "number")]
    pub size: u64,
    /// Bytes stored so far: the offset of the next part.
    #[ts(type = "number")]
    pub received: u64,
}

impl From<UploadSession> for UploadSessionDto {
    fn from(s: UploadSession) -> Self {
        Self {
            id: s.id.as_str().to_owned(),
            size: s.target.size,
            received: s.received,
        }
    }
}
