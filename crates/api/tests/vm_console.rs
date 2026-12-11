#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use futures_util::{SinkExt, StreamExt};
use lar_api::vms::{self, VmsState};
use lar_application::vms::{
    ChangeVmPower, CreateVm, CreationBoard, DeleteVm, DismissVmCreation, GetVms, OpenVmConsole,
    SetVmAutostart,
};
use lar_domain::DomainError;
use lar_domain::apps::{BackgroundTask, TaskRunner};
use lar_domain::files::RelativePath;
use lar_domain::vms::{
    ConsoleDialer, ConsoleLink, HostArch, HostFacts, Hypervisor, PowerAction, ProgressFn, ReadyImage, Vm,
    VmName, VmPlan, VmState, VmStorage,
};
use tokio::sync::mpsc;
use tokio_tungstenite::tungstenite::{Error as WsError, Message};

/// One machine `haos` whose VNC display is on port 5901.
struct Hv {
    state: VmState,
}

#[async_trait]
impl Hypervisor for Hv {
    async fn facts(&self) -> Result<HostFacts, DomainError> {
        Ok(HostFacts {
            arch: HostArch::X86_64,
            kvm_device: true,
            cpu_virt_flag: Some(true),
            virsh: true,
            libvirt_running: true,
            qemu: true,
            uefi_firmware: true,
            cpus: 4,
            memory_mib: 8192,
            home_interface: None,
        })
    }
    async fn list(&self) -> Result<Vec<Vm>, DomainError> {
        Ok(vec![Vm {
            name: VmName::parse("haos").unwrap(),
            uuid: "u-1".into(),
            state: self.state,
            vcpus: 2,
            memory_mib: 4096,
            autostart: false,
        }])
    }
    async fn create(&self, _: &VmPlan) -> Result<(), DomainError> {
        Ok(())
    }
    async fn power(&self, _: &VmName, _: PowerAction) -> Result<(), DomainError> {
        Ok(())
    }
    async fn vnc_port(&self, _: &VmName) -> Result<Option<u16>, DomainError> {
        Ok(Some(5901))
    }
    async fn set_autostart(&self, _: &VmName, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
    async fn delete(&self, _: &VmName, _: bool) -> Result<(), DomainError> {
        Ok(())
    }
}

/// A VNC server that greets, then echoes; records the ports dialled.
#[derive(Default)]
struct EchoDialer {
    ports: Mutex<Vec<u16>>,
}

struct EchoLink {
    tx: mpsc::UnboundedSender<Vec<u8>>,
    rx: tokio::sync::Mutex<mpsc::UnboundedReceiver<Vec<u8>>>,
}

#[async_trait]
impl ConsoleLink for EchoLink {
    async fn read(&self) -> Option<Vec<u8>> {
        self.rx.lock().await.recv().await
    }
    async fn write(&self, bytes: &[u8]) -> Result<(), DomainError> {
        let _ = self.tx.send(bytes.to_vec());
        Ok(())
    }
}

#[async_trait]
impl ConsoleDialer for EchoDialer {
    async fn dial(&self, port: u16) -> Result<Box<dyn ConsoleLink>, DomainError> {
        self.ports.lock().unwrap().push(port);
        let (tx, rx) = mpsc::unbounded_channel();
        tx.send(b"RFB 003.008\n".to_vec()).unwrap();
        Ok(Box::new(EchoLink {
            tx,
            rx: tokio::sync::Mutex::new(rx),
        }))
    }
}

/// Creation is never reached here.
struct NoDisks;

#[async_trait]
impl VmStorage for NoDisks {
    async fn iso(&self, _: &RelativePath) -> Result<std::path::PathBuf, DomainError> {
        Err(DomainError::Unavailable("test"))
    }
    async fn blank_disk(&self, _: &VmName, _: u32) -> Result<std::path::PathBuf, DomainError> {
        Err(DomainError::Unavailable("test"))
    }
    async fn image_disk(
        &self,
        _: &VmName,
        _: ReadyImage,
        _: &HostArch,
        _: u32,
        _: ProgressFn<'_>,
        _: &(dyn Fn() + Send + Sync),
    ) -> Result<std::path::PathBuf, DomainError> {
        Err(DomainError::Unavailable("test"))
    }
    async fn discard(&self, _: &VmName) {}
}

struct Parked;

impl TaskRunner for Parked {
    fn spawn(&self, _: BackgroundTask) {}
}

async fn serve(state: VmState, dialer: Arc<EchoDialer>) -> String {
    let hv = Arc::new(Hv { state });
    let board = Arc::new(CreationBoard::default());
    let state = VmsState {
        get: GetVms::new(hv.clone(), board.clone()),
        create: CreateVm::new(hv.clone(), Arc::new(NoDisks), board.clone(), Arc::new(Parked)),
        dismiss: DismissVmCreation::new(board),
        power: ChangeVmPower::new(hv.clone()),
        autostart: SetVmAutostart::new(hv.clone()),
        delete: DeleteVm::new(hv.clone()),
        console: OpenVmConsole::new(hv, dialer),
    };
    let app = axum::Router::new().nest("/api/v1/vms", vms::routes(state));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("ws://{addr}/api/v1/vms")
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

async fn next(
    ws: &mut tokio_tungstenite::WebSocketStream<tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>>,
) -> Message {
    tokio::time::timeout(Duration::from_secs(5), ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn relays_the_screen_both_ways() {
    let dialer = Arc::new(EchoDialer::default());
    let url = serve(VmState::Running, dialer.clone()).await;
    let (mut ws, _) = tokio_tungstenite::connect_async(format!("{url}/haos/console"))
        .await
        .unwrap();
    assert_eq!(*dialer.ports.lock().unwrap(), [5901]);
    let greeting = next(&mut ws).await;
    assert_eq!(greeting, Message::binary(b"RFB 003.008\n".to_vec()));
    ws.send(Message::binary(b"key".to_vec())).await.unwrap();
    let echo = next(&mut ws).await;
    assert_eq!(echo, Message::binary(b"key".to_vec()));
}

#[tokio::test]
async fn a_machine_that_is_off_has_no_screen() {
    let url = serve(VmState::ShutOff, Arc::default()).await;
    let err = tokio_tungstenite::connect_async(format!("{url}/haos/console"))
        .await
        .unwrap_err();
    let (status, body) = http_status(err);
    assert_eq!(status, 409);
    assert_eq!(body["code"], "vm_not_running");

    let err = tokio_tungstenite::connect_async(format!("{url}/nope/console"))
        .await
        .unwrap_err();
    assert_eq!(http_status(err).0, 404);
}

#[tokio::test]
async fn pages_from_another_origin_cannot_open_a_screen() {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    let url = serve(VmState::Running, Arc::default()).await;
    let mut req = format!("{url}/haos/console").into_client_request().unwrap();
    req.headers_mut()
        .insert("origin", "http://127.0.0.1:1".parse().unwrap());
    let (status, body) = http_status(tokio_tungstenite::connect_async(req).await.unwrap_err());
    assert_eq!(status, 403);
    assert_eq!(body["code"], "forbidden");
}
