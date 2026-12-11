use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use futures_util::{SinkExt as _, StreamExt as _};
use lar_domain::DomainError;
use lar_domain::vms::ConsoleLink;

use super::{VmsState, name};
use crate::error::ApiError;
use crate::terminal::same_origin;

/// `GET /api/v1/vms/{name}/console`: checks the page's origin and that the
/// machine is on, connects to its VNC server, then upgrades to a WebSocket
/// carrying the RFB bytes both ways (what noVNC speaks). Errors come before
/// the upgrade, as plain HTTP answers.
pub async fn handle(
    State(state): State<VmsState>,
    Path(raw): Path<String>,
    headers: HeaderMap,
    ws: WebSocketUpgrade,
) -> Result<Response, ApiError> {
    if !same_origin::allowed(&headers) {
        return Err(DomainError::Forbidden.into());
    }
    let link = state.console.execute(&name(&raw)?).await?;
    Ok(ws
        .protocols(["binary"])
        .on_upgrade(move |socket| bridge(socket, link)))
}

/// Screen and input run side by side; whichever side closes ends both, and
/// dropping the link closes the VNC connection.
async fn bridge(socket: WebSocket, link: Box<dyn ConsoleLink>) {
    let link = link.as_ref();
    let (mut tx, mut rx) = socket.split();
    let screen = async {
        while let Some(bytes) = link.read().await {
            if tx.send(Message::Binary(bytes.into())).await.is_err() {
                return;
            }
        }
        let _ = tx.send(Message::Close(None)).await;
    };
    let input = async {
        while let Some(Ok(msg)) = rx.next().await {
            match msg {
                Message::Binary(bytes) => {
                    if link.write(&bytes).await.is_err() {
                        return;
                    }
                }
                Message::Close(_) => return,
                // noVNC sends only binary frames; anything else is ignored.
                Message::Text(_) | Message::Ping(_) | Message::Pong(_) => {}
            }
        }
    };
    tokio::select! {
        () = screen => {}
        () = input => {}
    }
}
