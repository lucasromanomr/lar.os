use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Query, State};
use axum::response::Response;
use lar_application::terminal::TerminalSession;
use lar_domain::DomainError;
use lar_domain::terminal::TerminalSize;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::TerminalState;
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

/// `GET /api/v1/terminal/ws?cols=80&rows=24`: checks size and a free slot,
/// starts the shell, then upgrades to a WebSocket bridged to it.
pub async fn handle(
    State(state): State<TerminalState>,
    Query(query): Query<SizeQuery>,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    let session = state.open.execute(query.size()?).await?;
    Ok(ws.on_upgrade(move |socket| bridge(socket, session)))
}

async fn bridge(mut socket: WebSocket, session: TerminalSession) {
    let shell = &session.shell;
    loop {
        tokio::select! {
            out = shell.read() => match out {
                Some(bytes) => {
                    if socket.send(Message::Binary(bytes.into())).await.is_err() {
                        return; // dropping the session ends the shell
                    }
                }
                None => break,
            },
            msg = socket.recv() => match msg {
                // shortcut: input waits while the shell's input queue is full, and output
                // waits with it; pasting megabytes into a flood of output can stall the
                // session until it is closed. Split into two tasks if that shows up.
                Some(Ok(Message::Binary(bytes))) => {
                    if shell.write(bytes.to_vec()).await.is_err() {
                        break;
                    }
                }
                Some(Ok(Message::Text(text))) => control(&session, text.as_str()),
                // The close reply goes out on the next poll, which then yields None.
                Some(Ok(Message::Ping(_) | Message::Pong(_) | Message::Close(_))) => {}
                Some(Err(_)) | None => return,
            },
        }
    }
    let exit = TerminalServerMessage::Exit {
        code: shell.wait().await,
    };
    if let Ok(json) = serde_json::to_string(&exit) {
        let _ = socket.send(Message::Text(json.into())).await;
    }
    let _ = socket.send(Message::Close(None)).await;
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
