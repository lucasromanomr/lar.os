use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::response::Response;
use futures_util::stream::SplitStream;
use futures_util::{SinkExt as _, StreamExt as _};
use lar_application::terminal::TerminalSession;
use lar_domain::DomainError;
use lar_domain::terminal::TerminalSize;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{TerminalState, same_origin};
use crate::error::ApiError;

/// Text frames the browser sends over `GET /api/v1/terminal/ws`.
/// Binary frames carry raw keyboard input instead.
#[derive(Debug, Deserialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum TerminalClientMessage {
    Resize { cols: u16, rows: u16 },
}

/// Text frames the server sends. Binary frames carry raw terminal output.
#[derive(Debug, Serialize, TS)]
#[serde(tag = "type", rename_all = "camelCase")]
#[ts(export)]
pub enum TerminalServerMessage {
    /// The shell ended; `code` is null when a signal ended it. The socket closes next.
    Exit { code: Option<i32> },
}

#[derive(Debug, Deserialize)]
pub struct SizeQuery {
    cols: Option<String>,
    rows: Option<String>,
}

impl SizeQuery {
    fn size(&self) -> Result<TerminalSize, DomainError> {
        let parse = |v: &Option<String>, default: u16| match v {
            None => Ok(default),
            Some(s) => s
                .parse::<u16>()
                .map_err(|_| DomainError::Invalid(format!("terminal size must be a number, got {s:?}"))),
        };
        let fallback = TerminalSize::default();
        TerminalSize::new(
            parse(&self.cols, fallback.cols())?,
            parse(&self.rows, fallback.rows())?,
        )
    }
}

/// `GET /api/v1/terminal/ws?cols=80&rows=24`: checks the page's origin, the
/// size and a free slot, starts the shell, then upgrades to a WebSocket bridged to it.
pub async fn handle(
    State(state): State<TerminalState>,
    headers: HeaderMap,
    Query(query): Query<SizeQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    if !same_origin::allowed(&headers) {
        return Err(DomainError::Forbidden.into());
    }
    let session = state.open.execute(query.size()?).await?;
    Ok(ws.on_upgrade(move |socket| bridge(socket, session)))
}

/// Most keyboard input held for a shell that is not reading it. Past this the
/// session ends: nothing a person types or pastes gets close to it.
const MAX_QUEUED_INPUT: usize = 1024 * 1024;

/// Output and input run side by side, so a shell that stops reading input
/// never stops its output or hides that the browser left.
async fn bridge(socket: WebSocket, session: TerminalSession) {
    let shell = session.shell.as_ref();
    let (mut tx, mut rx) = socket.split();
    let output = async {
        while let Some(bytes) = shell.read().await {
            if tx.send(Message::Binary(bytes.into())).await.is_err() {
                return false;
            }
        }
        true
    };
    let terminal_closed = tokio::select! {
        closed = output => closed,
        () = pump_input(&session, &mut rx) => false,
    };
    if !terminal_closed {
        return; // the browser left: dropping the session ends the shell
    }
    // The terminal can close while a program it started keeps running; keep
    // watching the socket so leaving still ends it.
    let code = tokio::select! {
        code = shell.wait() => code,
        () = until_closed(&mut rx) => return,
    };
    if let Ok(json) = serde_json::to_string(&TerminalServerMessage::Exit { code }) {
        let _ = tx.send(Message::Text(json.into())).await;
    }
    let _ = tx.send(Message::Close(None)).await;
}

/// Feeds browser input to the shell until the socket closes. While the shell is
/// busy taking one batch, new input is queued and the socket is still read.
async fn pump_input(session: &TerminalSession, rx: &mut SplitStream<WebSocket>) {
    let shell = session.shell.as_ref();
    let mut queued: Vec<u8> = Vec::new();
    loop {
        let batch = std::mem::take(&mut queued);
        let busy = !batch.is_empty();
        let write = async move {
            if busy {
                shell.write(batch).await
            } else {
                std::future::pending().await
            }
        };
        tokio::pin!(write);
        loop {
            tokio::select! {
                // Cancel-safe: a write dropped here had not been accepted by the shell.
                written = &mut write => {
                    if written.is_err() {
                        return std::future::pending().await; // shell gone: let output finish
                    }
                    break;
                }
                msg = rx.next() => match msg {
                    Some(Ok(Message::Binary(bytes))) => {
                        if queued.len() + bytes.len() > MAX_QUEUED_INPUT {
                            return;
                        }
                        queued.extend_from_slice(&bytes);
                        if !busy {
                            break;
                        }
                    }
                    Some(Ok(Message::Text(text))) => control(session, text.as_str()),
                    // The close reply goes out on the next poll, which then yields None.
                    Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Close(_))) => {}
                    Some(Err(_)) | None => return,
                },
            }
        }
    }
}

/// Resolves once the browser has gone; anything it still sends is ignored.
async fn until_closed(rx: &mut SplitStream<WebSocket>) {
    while let Some(Ok(_)) = rx.next().await {}
}

/// Applies a control message. Bad ones are ignored so a client bug never kills the shell.
fn control(session: &TerminalSession, text: &str) {
    let result = serde_json::from_str::<TerminalClientMessage>(text)
        .map_err(|e| DomainError::Invalid(e.to_string()))
        .and_then(|TerminalClientMessage::Resize { cols, rows }| TerminalSize::new(cols, rows))
        .and_then(|size| session.shell.resize(size));
    if let Err(e) = result {
        tracing::debug!(error = %e, "terminal control message ignored");
    }
}
