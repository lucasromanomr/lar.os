use axum::body::Body;
use axum::extract::{Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use lar_domain::DomainError;
use lar_domain::files::{ByteRange, Download, RelativePath};
use serde::Deserialize;

use super::{FilesState, flag};
use crate::error::ApiError;

#[derive(Debug, Deserialize)]
pub struct DownloadQuery {
    path: String,
    inline: Option<String>,
}

/// `GET /api/v1/files/download?path=<file>[&inline=1]`, streamed, with single `Range` support.
pub async fn handle(
    State(state): State<FilesState>,
    Query(q): Query<DownloadQuery>,
    request_headers: HeaderMap,
) -> Result<Response, ApiError> {
    let path = RelativePath::parse(&q.path)?;
    let download = state
        .download
        .execute(&path, requested_range(&request_headers))
        .await?;
    let disposition = if flag(q.inline.as_deref()) {
        "inline"
    } else {
        "attachment"
    };
    let modified = match &download {
        Download::Full { entry, .. } | Download::Partial { entry, .. } => {
            Some(super::rfc3339(entry.modified))
        }
        Download::RangeNotSatisfiable { .. } => None,
    };
    let mut response = respond(download, disposition)?;
    if let Some(modified) = modified {
        // The text editor sends this back when saving, to catch changes made elsewhere.
        response.headers_mut().insert(MODIFIED_HEADER, value(modified)?);
    }
    Ok(response)
}

/// Header with the file's `modified` (RFC 3339, as listings show it) on signed-in downloads.
pub const MODIFIED_HEADER: &str = "x-lar-modified";

/// The single byte range of the request's `Range` header, if it has a usable one.
/// Also used by public share-link downloads.
pub(crate) fn requested_range(headers: &HeaderMap) -> Option<ByteRange> {
    headers
        .get(header::RANGE)
        .and_then(|v| v.to_str().ok())
        .and_then(parse_range)
}

/// Turns a [`Download`] into a streamed `200`, `206` or `416` with safe headers
/// (`nosniff`, sandbox CSP, RFC 6266 file name). Also used by share links.
pub(crate) fn respond(download: Download, disposition: &str) -> Result<Response, ApiError> {
    let mut headers = HeaderMap::new();
    headers.insert(header::ACCEPT_RANGES, HeaderValue::from_static("bytes"));
    let (status, entry, length, body) = match download {
        Download::Full { entry, body } => (StatusCode::OK, entry.clone(), entry.size_bytes, body),
        Download::Partial {
            entry,
            first,
            last,
            body,
        } => {
            let size = entry.size_bytes;
            headers.insert(
                header::CONTENT_RANGE,
                value(format!("bytes {first}-{last}/{size}"))?,
            );
            (StatusCode::PARTIAL_CONTENT, entry, last - first + 1, body)
        }
        Download::RangeNotSatisfiable { size } => {
            headers.insert(header::CONTENT_RANGE, value(format!("bytes */{size}"))?);
            return Ok((StatusCode::RANGE_NOT_SATISFIABLE, headers).into_response());
        }
    };

    let mime = mime_guess::from_path(&entry.name).first_or_octet_stream();
    headers.insert(header::CONTENT_TYPE, value(mime.to_string())?);
    headers.insert(header::CONTENT_LENGTH, HeaderValue::from(length));
    headers.insert(
        header::CONTENT_DISPOSITION,
        value(content_disposition(disposition, &entry.name))?,
    );
    // Anything can be in the files root: never sniff it, never run its scripts as us.
    headers.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        HeaderValue::from_static("sandbox"),
    );
    Ok((status, headers, Body::from_stream(body)).into_response())
}

fn value(text: String) -> Result<HeaderValue, ApiError> {
    HeaderValue::try_from(text).map_err(|e| ApiError(DomainError::external("http header", e)))
}

/// One `bytes=` range. Several ranges or bad syntax read as no range, so the
/// whole file goes out, as HTTP allows.
fn parse_range(header: &str) -> Option<ByteRange> {
    let spec = header.trim().strip_prefix("bytes=")?;
    let (first, last) = spec.trim().split_once('-')?;
    let number = |s: &str| s.trim().parse::<u64>().ok();
    match (first.trim().is_empty(), last.trim().is_empty()) {
        (true, false) => Some(ByteRange::Last(number(last)?)),
        (false, true) => Some(ByteRange::From {
            start: number(first)?,
            end: None,
        }),
        (false, false) => {
            let (start, end) = (number(first)?, number(last)?);
            (end >= start).then_some(ByteRange::From {
                start,
                end: Some(end),
            })
        }
        (true, true) => None,
    }
}

/// `attachment; filename="ascii fallback"; filename*=UTF-8''percent-encoded` (RFC 6266 / 5987).
fn content_disposition(kind: &str, name: &str) -> String {
    let fallback: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_graphic() && c != '"' && c != '\\' || c == ' ' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let mut encoded = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() || b"!#$&+-.^_`|~".contains(&byte) {
            encoded.push(char::from(byte));
        } else {
            encoded.push_str(&format!("%{byte:02X}"));
        }
    }
    format!("{kind}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_single_ranges_only() {
        let from = |start, end| Some(ByteRange::From { start, end });
        assert_eq!(parse_range("bytes=0-99"), from(0, Some(99)));
        assert_eq!(parse_range("bytes=5-"), from(5, None));
        assert_eq!(parse_range("bytes=-20"), Some(ByteRange::Last(20)));
        assert_eq!(parse_range(" bytes= 1 - 2 "), from(1, Some(2)));
        for bad in [
            "bytes=0-1,5-6",
            "bytes=-",
            "bytes=a-b",
            "items=0-1",
            "bytes=5-1",
            "0-1",
            "bytes=--1",
        ] {
            assert_eq!(parse_range(bad), None, "{bad}");
        }
    }

    #[test]
    fn disposition_survives_any_name() {
        assert_eq!(
            content_disposition("attachment", "résumé \"final\".pdf"),
            "attachment; filename=\"r_sum_ _final_.pdf\"; \
             filename*=UTF-8''r%C3%A9sum%C3%A9%20%22final%22.pdf"
        );
        let odd = content_disposition("inline", "a\r\nb;c");
        assert!(HeaderValue::try_from(odd).is_ok());
    }
}
