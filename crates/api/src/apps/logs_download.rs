//! `GET /api/v1/apps/{id}/logs/download`: an app's recent output as a text file.

use std::time::SystemTime;

use axum::body::{Body, Bytes};
use axum::extract::{Path, Query, State};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::apps::{AppId, LogLine, LogTail};
use serde::Deserialize;
use time::OffsetDateTime;

use super::AppsState;
use crate::error::ApiError;

/// Query: `service` keeps one service's lines; `tail` (1 to 100,000, default
/// 10,000) is how many lines to read. Kept as text so bad values get our JSON error.
#[derive(Debug, Deserialize)]
pub struct DownloadParams {
    service: Option<String>,
    tail: Option<String>,
}

/// Streams `<id>-logs-<UTC time>.txt`, one `service | text` line per output
/// line, without holding the file in memory. Errors before the first byte
/// are JSON; a read error later ends the file early (and is logged).
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Query(p): Query<DownloadParams>,
) -> Result<Response, ApiError> {
    let id = AppId::parse(&id)?;
    let tail = match p.tail.as_deref() {
        None => LogTail::DOWNLOAD_DEFAULT,
        Some(raw) => LogTail::for_download(
            raw.parse()
                .map_err(|_| DomainError::Invalid("tail must be a number".into()))?,
        )?,
    };
    let service = p.service.filter(|s| !s.is_empty());
    let lines = state.download_logs.execute(&id, service, tail).await?;
    let body = lines
        .take_while(|line| {
            if let Err(e) = line {
                tracing::warn!(error = %e, "log download ended early");
            }
            std::future::ready(line.is_ok())
        })
        .filter_map(|line| std::future::ready(line.ok().map(|l| Ok::<_, std::io::Error>(text(&l)))));
    let disposition = format!("attachment; filename=\"{}\"", file_name(&id, SystemTime::now()));
    Ok((
        [
            (header::CONTENT_TYPE, "text/plain; charset=utf-8".to_owned()),
            (header::CONTENT_DISPOSITION, disposition),
        ],
        Body::from_stream(body),
    )
        .into_response())
}

fn text(line: &LogLine) -> Bytes {
    Bytes::from(format!("{} | {}\n", line.service, line.text))
}

/// `jellyfin-logs-20261210T101500Z.txt`; ids are `[a-z0-9-]`, safe in a header.
fn file_name(id: &AppId, now: SystemTime) -> String {
    let t = OffsetDateTime::from(now);
    format!(
        "{id}-logs-{:04}{:02}{:02}T{:02}{:02}{:02}Z.txt",
        t.year(),
        u8::from(t.month()),
        t.day(),
        t.hour(),
        t.minute(),
        t.second()
    )
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use super::*;

    #[test]
    fn names_the_file_by_app_and_utc_time() {
        let at = UNIX_EPOCH + Duration::from_secs(1_765_000_000);
        let id = AppId::parse("jellyfin").unwrap();
        assert_eq!(file_name(&id, at), "jellyfin-logs-20251206T054640Z.txt");
    }
}
