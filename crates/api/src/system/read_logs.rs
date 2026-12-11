//! HTTP queries and streaming responses for the system journal.

use std::convert::Infallible;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Json;
use axum::extract::{Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, TryStreamExt};
use lar_domain::DomainError;
use lar_domain::system::{JournalEntry, JournalPriority, JournalQuery, JournalSource, JournalTail};
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

use super::SystemState;
use crate::error::ApiError;

/// Query of `GET /api/v1/system/logs`, kept as text so bad values get our JSON error.
#[derive(Debug, Deserialize)]
pub struct LogsParams {
    source: Option<String>,
    tail: Option<String>,
    follow: Option<String>,
}

/// How urgent a journal entry is.
#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum JournalPriorityDto {
    Error,
    Warning,
    Notice,
    Info,
    Debug,
}

/// One entry of the system journal.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct JournalEntryDto {
    /// RFC 3339, UTC, with microseconds.
    pub at: String,
    pub priority: JournalPriorityDto,
    /// The program that wrote it; empty when unknown.
    pub identifier: String,
    pub message: String,
    /// Full tracing target when available.
    pub target: Option<String>,
    /// Ordered fields from the tracing event.
    pub fields: Vec<LogFieldDto>,
}

/// A key and its rendered value from a tracing event.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogFieldDto {
    /// Tracing field name.
    pub key: String,
    /// Rendered field value.
    pub value: String,
}

impl From<JournalEntry> for JournalEntryDto {
    fn from(e: JournalEntry) -> Self {
        Self {
            at: rfc3339(e.at),
            priority: match e.priority {
                JournalPriority::Error => JournalPriorityDto::Error,
                JournalPriority::Warning => JournalPriorityDto::Warning,
                JournalPriority::Notice => JournalPriorityDto::Notice,
                JournalPriority::Info => JournalPriorityDto::Info,
                JournalPriority::Debug => JournalPriorityDto::Debug,
            },
            identifier: e.identifier,
            message: e.message,
            target: e.target,
            fields: e
                .fields
                .into_iter()
                .map(|f| LogFieldDto {
                    key: f.key,
                    value: f.value,
                })
                .collect(),
        }
    }
}

fn rfc3339(t: SystemTime) -> String {
    let nanos = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    OffsetDateTime::from_unix_timestamp_nanos(i128::try_from(nanos).unwrap_or(0))
        .ok()
        .and_then(|t| t.format(&Rfc3339).ok())
        .unwrap_or_default()
}

fn query(p: &LogsParams) -> Result<JournalQuery, DomainError> {
    let source = JournalSource::parse(p.source.as_deref().unwrap_or("lar"))?;
    let tail = match p.tail.as_deref() {
        None => JournalTail::DEFAULT,
        Some(raw) => JournalTail::new(
            raw.parse()
                .map_err(|_| DomainError::Invalid("tail must be a number".into()))?,
        )?,
    };
    let follow = match p.follow.as_deref() {
        None | Some("false" | "0") => false,
        Some("true" | "1") => true,
        Some(_) => return Err(DomainError::Invalid("follow must be true or false".into())),
    };
    Ok(JournalQuery { source, tail, follow })
}

/// `GET /api/v1/system/logs?source=lar|kernel|system&tail=500`: the last entries as a JSON
/// array. With `follow=true`, a server-sent event stream: an `entry` event each, live, ending
/// on server shutdown.
pub async fn handle(
    State(state): State<SystemState>,
    Query(p): Query<LogsParams>,
) -> Result<Response, ApiError> {
    let query = query(&p)?;
    let entries = state.read_journal.execute(query).await?;
    if !query.follow {
        let entries: Vec<JournalEntryDto> = entries.map_ok(Into::into).try_collect().await?;
        return Ok(Json(entries).into_response());
    }
    let events = entries
        .map(|entry| {
            let event = match entry {
                Ok(entry) => Event::default()
                    .event("entry")
                    .json_data(JournalEntryDto::from(entry))
                    .unwrap_or_else(|_| Event::default().comment("unreadable entry")),
                Err(e) => {
                    tracing::warn!(error = %e, "journal stream failed");
                    Event::default().event("error").data("journal stream failed")
                }
            };
            Ok::<_, Infallible>(event)
        })
        .take_until(state.shutdown.clone().cancelled_owned());
    Ok(Sse::new(events).keep_alive(KeepAlive::default()).into_response())
}
