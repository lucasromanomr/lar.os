use axum::Json;
use axum::body::Body;
use axum::extract::{Query, State};
use lar_application::files::{MAX_TEXT_BYTES, SaveMode};
use lar_domain::DomainError;
use lar_domain::files::RelativePath;
use serde::Deserialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;

use super::{EntryDto, FilesState, flag};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct SaveTextQuery {
    path: String,
    /// The `modified` the editor loaded (RFC 3339); absent to create a new file.
    expected: Option<String>,
    /// `1` replaces the file whatever its state (after the person chose to keep theirs).
    overwrite: Option<String>,
}

/// `PUT /api/v1/files/text?path=<file>[&expected=<modified>|&overwrite=1]`; the body is the
/// UTF-8 text.
/// Answers the saved entry, whose `modified` the editor sends with its next save.
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<SaveTextQuery>,
    body: Body,
) -> Result<Json<EntryDto>, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let mode = match (flag(q.overwrite.as_deref()), q.expected) {
        (true, _) => SaveMode::Overwrite,
        (false, Some(raw)) => SaveMode::IfUnchanged(
            OffsetDateTime::parse(&raw, &Rfc3339)
                .map(std::time::SystemTime::from)
                .map_err(|_| DomainError::Invalid("expected is not an RFC 3339 time".into()))?,
        ),
        (false, None) => SaveMode::Create,
    };
    // One byte over the limit is enough for the use case to refuse it with its own code.
    let text = axum::body::to_bytes(body, MAX_TEXT_BYTES + 1)
        .await
        .map_err(|_| DomainError::invalid("text_too_large", "the text is larger than 5 MiB"))?;
    Ok(Json(state.save_text.execute(&path, mode, text).await?.into()))
}
