use std::convert::Infallible;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use futures_util::{StreamExt, TryStreamExt};
use lar_domain::DomainError;
use lar_domain::apps::{AppId, LogLine, LogQuery, LogSource, LogTail};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::AppsState;
use crate::error::ApiError;

/// Query of `GET /api/v1/apps/{id}/logs`, kept as text so bad values get our JSON error.
#[derive(Debug, Deserialize)]
pub struct LogsParams {
    tail: Option<String>,
    follow: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub enum LogSourceDto {
    Stdout,
    Stderr,
}

/// One line of app output.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct LogLineDto {
    pub service: String,
    pub source: LogSourceDto,
    pub text: String,
}

impl From<LogLine> for LogLineDto {
    fn from(l: LogLine) -> Self {
        Self {
            service: l.service,
            source: match l.source {
                LogSource::Stdout => LogSourceDto::Stdout,
                LogSource::Stderr => LogSourceDto::Stderr,
            },
            text: l.text,
        }
    }
}

/// `GET /api/v1/apps/{id}/logs?tail=200`: the last lines as a JSON array.
/// With `follow=true`, a server-sent event stream: a `log` event per line, live.
pub async fn handle(
    State(state): State<AppsState>,
    Path(id): Path<String>,
    Query(p): Query<LogsParams>,
) -> Result<Response, ApiError> {
    let id = AppId::parse(&id)?;
    let tail = match p.tail.as_deref() {
        None => LogTail::DEFAULT,
        Some(raw) => LogTail::new(
            raw.parse()
                .map_err(|_| DomainError::Invalid("tail must be a number".into()))?,
        )?,
    };
    let follow = match p.follow.as_deref() {
        None | Some("false" | "0") => false,
        Some("true" | "1") => true,
        Some(_) => return Err(DomainError::Invalid("follow must be true or false".into()).into()),
    };
    let lines = state.logs.execute(&id, LogQuery { tail, follow }).await?;

    if !follow {
        let lines: Vec<LogLineDto> = lines.map_ok(Into::into).try_collect().await?;
        return Ok(Json(lines).into_response());
    }
    let events = lines.map(|line| {
        let event = match line {
            Ok(line) => Event::default()
                .event("log")
                .json_data(LogLineDto::from(line))
                .unwrap_or_else(|_| Event::default().comment("unreadable line")),
            Err(e) => {
                tracing::warn!(error = %e, "log stream failed");
                Event::default().event("error").data("log stream failed")
            }
        };
        Ok::<_, Infallible>(event)
    });
    Ok(Sse::new(events).keep_alive(KeepAlive::default()).into_response())
}
