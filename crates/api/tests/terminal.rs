#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use lar_api::terminal::{self, TerminalState};
use lar_application::terminal::{MAX_SESSIONS, OpenTerminal};
use lar_domain::DomainError;
use lar_domain::terminal::{Shell, ShellSpawner, TerminalSize};
use tokio::sync::{Mutex, mpsc, watch};
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

/// Echoes typed bytes back like a terminal; typing `exit\n` ends it with code 3.
/// Records the last resize.
struct EchoShell {
    out_tx: std::sync::Mutex<Option<mpsc::UnboundedSender<Vec<u8>>>>,
    out_rx: Mutex<mpsc::UnboundedReceiver<Vec<u8>>>,
    size: watch::Sender<TerminalSize>,
}

#[async_trait]
impl Shell for EchoShell {
    async fn read(&self) -> Option<Vec<u8>> {
        self.out_rx.lock().await.recv().await
    }
    fn write(&self, bytes: Vec<u8>) -> Result<(), DomainError> {
        let mut tx = self.out_tx.lock().unwrap();
        if let Some(out) = tx.as_ref() {
            let _ = out.send(bytes.clone());
        }
        if bytes == b"exit\n" {
            tx.take(); // closes the output stream, like a shell that exited
        }
        Ok(())
    }
    fn resize(&self, size: TerminalSize) -> Result<(), DomainError> {
        self.size.send_replace(size);
        Ok(())
    }
    async fn wait(&self) -> Option<i32> {
        Some(3)
    }
}

#[derive(Default)]
struct EchoSpawner {
    sizes: std::sync::Mutex<Vec<watch::Receiver<TerminalSize>>>,
}

#[async_trait]
impl ShellSpawner for EchoSpawner {
    async fn spawn(&self, size: TerminalSize) -> Result<Box<dyn Shell>, DomainError> {
        let (tx, rx) = mpsc::unbounded_channel();
        let (size_tx, size_rx) = watch::channel(size);
        self.sizes.lock().unwrap().push(size_rx);
        Ok(Box::new(EchoShell {
            out_tx: std::sync::Mutex::new(Some(tx)),
            out_rx: Mutex::new(rx),
            size: size_tx,
        }))
    }
}

async fn serve(spawner: Arc<EchoSpawner>) -> String {
    let state = TerminalState {
        open: OpenTerminal::new(spawner),
    };
    let app = axum::Router::new().nest("/api/v1/terminal", terminal::routes(state));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("ws://{addr}/api/v1/terminal/ws")
}

async fn next(
    ws: &mut tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
) -> Option<Message> {
    tokio::time::timeout(Duration::from_secs(5), ws.next())
        .await
        .unwrap()
        .map(Result::unwrap)
}

fn http_status(err: WsError) -> (u16, serde_json::Value) {
    match err {
        WsError::Http(res) => (
            res.status().as_u16(),
            serde_json::from_slice(res.body().as_deref().unwrap_or_default()).unwrap_or_default(),
        ),
        other => panic!("expected an HTTP error, got {other}"),
    }
}

#[tokio::test]
async fn round_trip_resize_and_exit() {
    let spawner = Arc::new(EchoSpawner::default());
    let url = serve(spawner.clone()).await;
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("{url}?cols=100&rows=30"))
        .await
        .unwrap();
    let mut size = spawner.sizes.lock().unwrap()[0].clone();
    assert_eq!(*size.borrow(), TerminalSize::new(100, 30).unwrap());

    ws.send(Message::binary(b"echo lar-ok\n".to_vec())).await.unwrap();
    let Some(Message::Binary(out)) = next(&mut ws).await else {
        panic!("expected terminal output");
    };
    assert!(String::from_utf8_lossy(&out).contains("lar-ok"));

    ws.send(Message::text(r#"{"type":"resize","cols":120,"rows":40}"#))
        .await
        .unwrap();
    ws.send(Message::text(r#"{"type":"resize","cols":1,"rows":1}"#))
        .await
        .unwrap();
    ws.send(Message::text("not json")).await.unwrap();
    size.changed().await.unwrap();
    assert_eq!(*size.borrow(), TerminalSize::new(120, 40).unwrap());

    ws.send(Message::binary(b"exit\n".to_vec())).await.unwrap();
    let Some(Message::Binary(_)) = next(&mut ws).await else {
        panic!("expected the echoed exit");
    };
    let Some(Message::Text(exit)) = next(&mut ws).await else {
        panic!("expected the exit message");
    };
    let exit: serde_json::Value = serde_json::from_str(exit.as_str()).unwrap();
    assert_eq!(exit, serde_json::json!({ "type": "exit", "code": 3 }));
    assert!(matches!(next(&mut ws).await, Some(Message::Close(_)) | None));
}

#[tokio::test]
async fn bad_size_is_400_before_upgrade() {
    let url = serve(Arc::default()).await;
    for query in ["cols=5&rows=24", "cols=80&rows=999", "cols=abc"] {
        let err = tokio_tungstenite::connect_async(format!("{url}?{query}"))
            .await
            .unwrap_err();
        let (status, body) = http_status(err);
        assert_eq!(status, 400, "{query}");
        assert_eq!(body["code"], "invalid", "{query}");
    }
}

#[tokio::test]
async fn too_many_sessions_is_409_until_one_closes() {
    let url = serve(Arc::default()).await;
    let mut open = Vec::new();
    for _ in 0..MAX_SESSIONS {
        open.push(tokio_tungstenite::connect_async(&url).await.unwrap().0);
    }
    let (status, body) = http_status(tokio_tungstenite::connect_async(&url).await.unwrap_err());
    assert_eq!(status, 409);
    assert_eq!(body["code"], "conflict");

    let mut closed = open.pop().unwrap();
    closed.close(None).await.unwrap();
    while next(&mut closed).await.is_some() {}
    // The server frees the slot once it sees the close; retry briefly.
    for _ in 0..50 {
        if tokio_tungstenite::connect_async(&url).await.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("slot was not freed after the socket closed");
}

/// Shells that misbehave; output ends only for `ClosedButRunning` and `wait`
/// never does.
#[derive(Clone, Copy)]
enum Stuck {
    /// Takes input but never reads it (within its budget).
    NeverReads,
    /// The terminal closed while the program it started lives on.
    ClosedButRunning,
    /// Refuses input as a shell that has gone, while its output stays open.
    InputRefused,
    /// Every write finds the input budget spent.
    OverBudget,
}

struct StuckShell(Stuck);

#[async_trait]
impl Shell for StuckShell {
    async fn read(&self) -> Option<Vec<u8>> {
        match self.0 {
            Stuck::ClosedButRunning => None,
            _ => std::future::pending().await,
        }
    }
    fn write(&self, _bytes: Vec<u8>) -> Result<(), DomainError> {
        match self.0 {
            Stuck::NeverReads | Stuck::ClosedButRunning => Ok(()),
            Stuck::InputRefused => Err(DomainError::Conflict("the shell has exited".into())),
            Stuck::OverBudget => Err(DomainError::RateLimited),
        }
    }
    fn resize(&self, _size: TerminalSize) -> Result<(), DomainError> {
        Ok(())
    }
    async fn wait(&self) -> Option<i32> {
        std::future::pending().await
    }
}

#[async_trait]
impl ShellSpawner for Stuck {
    async fn spawn(&self, _size: TerminalSize) -> Result<Box<dyn Shell>, DomainError> {
        Ok(Box::new(StuckShell(*self)))
    }
}

async fn serve_with(spawner: Arc<dyn ShellSpawner>) -> String {
    let state = TerminalState {
        open: OpenTerminal::new(spawner),
    };
    let app = axum::Router::new().nest("/api/v1/terminal", terminal::routes(state));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("ws://{addr}/api/v1/terminal/ws")
}

/// Fills every slot, closes the sockets, and checks the slots come back.
async fn slots_are_freed_on_close(url: &str, input: bool) {
    let mut open = Vec::new();
    for _ in 0..MAX_SESSIONS {
        let (mut ws, _) = tokio_tungstenite::connect_async(url).await.unwrap();
        if input {
            ws.send(Message::binary(b"never read\n".to_vec())).await.unwrap();
            ws.send(Message::binary(b"queued\n".to_vec())).await.unwrap();
        }
        open.push(ws);
    }
    for mut ws in open {
        ws.close(None).await.unwrap();
    }
    for _ in 0..100 {
        if tokio_tungstenite::connect_async(url).await.is_ok() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("slots were not freed after the sockets closed");
}

#[tokio::test]
async fn a_shell_that_never_reads_input_still_ends_when_the_browser_leaves() {
    let url = serve_with(Arc::new(Stuck::NeverReads)).await;
    slots_are_freed_on_close(&url, true).await;
}

#[tokio::test]
async fn a_program_outliving_its_terminal_ends_when_the_browser_leaves() {
    let url = serve_with(Arc::new(Stuck::ClosedButRunning)).await;
    slots_are_freed_on_close(&url, false).await;
}

#[tokio::test]
async fn a_shell_refusing_input_still_ends_when_the_browser_leaves() {
    let url = serve_with(Arc::new(Stuck::InputRefused)).await;
    slots_are_freed_on_close(&url, true).await;
}

#[tokio::test]
async fn input_past_the_budget_ends_the_session() {
    let url = serve_with(Arc::new(Stuck::OverBudget)).await;
    let (mut ws, _) = tokio_tungstenite::connect_async(&url).await.unwrap();
    ws.send(Message::binary(b"too much\n".to_vec())).await.unwrap();
    // The server drops the socket; read until the stream ends either way.
    tokio::time::timeout(Duration::from_secs(5), async {
        while let Some(Ok(_)) = ws.next().await {}
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn pages_from_another_origin_cannot_open_a_terminal() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    let url = serve(Arc::default()).await;
    let mut req = url.as_str().into_client_request().unwrap();
    req.headers_mut()
        .insert("origin", "http://127.0.0.1:1".parse().unwrap());
    let (status, body) = http_status(tokio_tungstenite::connect_async(req).await.unwrap_err());
    assert_eq!(status, 403);
    assert_eq!(body["code"], "forbidden");

    let mut req = url.as_str().into_client_request().unwrap();
    let own = format!("http://{}", req.uri().authority().unwrap());
    req.headers_mut().insert("origin", own.parse().unwrap());
    assert!(tokio_tungstenite::connect_async(req).await.is_ok());
}
