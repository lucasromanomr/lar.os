#![allow(clippy::unwrap_used)] // test helpers: a panic is the failure report

#[allow(dead_code)] // shared with the other tests
mod support {
    pub mod no_session;
}

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::Router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use http_body_util::BodyExt;
use lar_api::vms::{self, VmsState};
use lar_application::vms::{
    ChangeVmPower, CreateVm, CreationBoard, DeleteVm, DismissVmCreation, GetVms, OpenVmConsole,
    SetVmAutostart,
};
use lar_domain::DomainError;
use std::path::PathBuf;

use lar_domain::apps::{BackgroundTask, TaskRunner};
use lar_domain::files::RelativePath;
use lar_domain::vms::{
    ConsoleDialer, ConsoleLink, HostArch, HostFacts, Hypervisor, PowerAction, ProgressFn, ReadyImage, Vm,
    VmName, VmPlan, VmState, VmStorage,
};
use serde_json::{Value, json};
use support::no_session::without_session;
use tower::ServiceExt;

/// libvirt in memory with one machine, recording changes.
struct Hv {
    facts: Mutex<HostFacts>,
    state: Mutex<VmState>,
    log: Mutex<Vec<String>>,
}

impl Hv {
    fn new(state: VmState) -> Arc<Self> {
        Arc::new(Self {
            facts: Mutex::new(HostFacts {
                arch: HostArch::Aarch64,
                kvm_device: true,
                cpu_virt_flag: None,
                virsh: true,
                libvirt_running: true,
                qemu: true,
                uefi_firmware: true,
                cpus: 4,
                memory_mib: 8192,
                home_interface: Some("eth0".into()),
            }),
            state: Mutex::new(state),
            log: Mutex::new(Vec::new()),
        })
    }
}

#[async_trait]
impl Hypervisor for Hv {
    async fn facts(&self) -> Result<HostFacts, DomainError> {
        Ok(self.facts.lock().unwrap().clone())
    }
    async fn list(&self) -> Result<Vec<Vm>, DomainError> {
        Ok(vec![Vm {
            name: VmName::parse("haos").unwrap(),
            uuid: "u-1".into(),
            state: *self.state.lock().unwrap(),
            vcpus: 2,
            memory_mib: 4096,
            autostart: false,
        }])
    }
    async fn create(&self, plan: &VmPlan) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("create {}", plan.name));
        Ok(())
    }
    async fn power(&self, name: &VmName, action: PowerAction) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("{action:?} {name}"));
        Ok(())
    }
    async fn vnc_port(&self, _: &VmName) -> Result<Option<u16>, DomainError> {
        Ok(None)
    }
    async fn set_autostart(&self, name: &VmName, on: bool) -> Result<(), DomainError> {
        self.log.lock().unwrap().push(format!("autostart {name} {on}"));
        Ok(())
    }
    async fn delete(&self, name: &VmName, keep_disks: bool) -> Result<(), DomainError> {
        self.log
            .lock()
            .unwrap()
            .push(format!("delete {name} {keep_disks}"));
        Ok(())
    }
}

/// Disks in memory: an ISO path only resolves under `isos/`.
struct Disks;

#[async_trait]
impl VmStorage for Disks {
    async fn iso(&self, path: &RelativePath) -> Result<PathBuf, DomainError> {
        if !path.as_str().starts_with("isos/") {
            return Err(DomainError::invalid("vm_iso_invalid", "not an ISO"));
        }
        Ok(PathBuf::from("/DATA").join(path.as_str()))
    }
    async fn blank_disk(&self, name: &VmName, _: u32) -> Result<PathBuf, DomainError> {
        Ok(PathBuf::from(format!("/vms/{name}.qcow2")))
    }
    async fn image_disk(
        &self,
        name: &VmName,
        _: ReadyImage,
        _: &HostArch,
        _: u32,
        _: ProgressFn<'_>,
        _: &(dyn Fn() + Send + Sync),
    ) -> Result<PathBuf, DomainError> {
        Ok(PathBuf::from(format!("/vms/{name}.qcow2")))
    }
    async fn discard(&self, _: &VmName) {}
}

/// The console has its own tests (`vm_console.rs`); here it is never reached.
struct NoScreen;

#[async_trait]
impl ConsoleDialer for NoScreen {
    async fn dial(&self, _: u16) -> Result<Box<dyn ConsoleLink>, DomainError> {
        Err(DomainError::external("vnc", "no screen"))
    }
}

/// Keeps background work for the test to inspect; it never runs.
struct Parked;

impl TaskRunner for Parked {
    fn spawn(&self, _: BackgroundTask) {}
}

fn app(hv: Arc<Hv>) -> Router {
    let board = Arc::new(CreationBoard::default());
    let state = VmsState {
        get: GetVms::new(hv.clone(), board.clone()),
        create: CreateVm::new(hv.clone(), Arc::new(Disks), board.clone(), Arc::new(Parked)),
        dismiss: DismissVmCreation::new(board),
        power: ChangeVmPower::new(hv.clone()),
        autostart: SetVmAutostart::new(hv.clone()),
        delete: DeleteVm::new(hv.clone()),
        console: OpenVmConsole::new(hv, Arc::new(NoScreen)),
    };
    Router::new().nest("/api/v1/vms", vms::routes(state))
}

async fn call(app: Router, method: &str, uri: &str, body: Option<Value>) -> (StatusCode, Value) {
    let request = Request::builder().method(method).uri(uri);
    let request = match body {
        Some(b) => request
            .header("content-type", "application/json")
            .body(Body::from(b.to_string())),
        None => request.body(Body::empty()),
    };
    let response = app.oneshot(request.unwrap()).await.unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
}

#[tokio::test]
async fn lists_support_and_machines() {
    let (status, body) = call(app(Hv::new(VmState::Running)), "GET", "/api/v1/vms", None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "support": {
                "ready": true, "arch": "aarch64", "problems": [], "cpus": 4, "memoryMib": 8192,
                "homeInterface": "eth0"
            },
            "machines": [{
                "name": "haos", "uuid": "u-1", "state": "running", "vcpus": 2,
                "memoryMib": 4096, "autostart": false
            }],
            "creating": []
        })
    );
}

#[tokio::test]
async fn a_host_without_libvirt_lists_what_is_missing() {
    let hv = Hv::new(VmState::Running);
    {
        let mut f = hv.facts.lock().unwrap();
        f.virsh = false;
        f.uefi_firmware = false;
    }
    let (_, body) = call(app(hv.clone()), "GET", "/api/v1/vms", None).await;
    assert_eq!(body["support"]["ready"], false);
    assert_eq!(
        body["support"]["problems"],
        json!(["vms_libvirt_missing", "vms_firmware_missing"])
    );
    assert_eq!(body["machines"], json!([]));
    let (status, body) = call(
        app(hv),
        "POST",
        "/api/v1/vms/haos/power",
        Some(json!({ "action": "start" })),
    )
    .await;
    assert_eq!(status, StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["code"], "vms_not_ready");
}

#[tokio::test]
async fn power_actions_follow_the_state() {
    let hv = Hv::new(VmState::ShutOff);
    let start = Some(json!({ "action": "start" }));
    let (status, _) = call(app(hv.clone()), "POST", "/api/v1/vms/haos/power", start).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let off = Some(json!({ "action": "forceOff" }));
    let (status, body) = call(app(hv.clone()), "POST", "/api/v1/vms/haos/power", off).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "vm_not_running");
    assert_eq!(*hv.log.lock().unwrap(), ["Start haos"]);
}

#[tokio::test]
async fn bad_names_actions_and_unknown_machines() {
    let hv = Hv::new(VmState::ShutOff);
    let start = json!({ "action": "start" });
    let (status, body) = call(
        app(hv.clone()),
        "POST",
        "/api/v1/vms/..%2Fetc/power",
        Some(start.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["code"], "vm_name_invalid");
    let (status, _) = call(app(hv.clone()), "POST", "/api/v1/vms/other/power", Some(start)).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let wrong = Some(json!({ "action": "explode" }));
    let (status, _) = call(app(hv.clone()), "POST", "/api/v1/vms/haos/power", wrong).await;
    assert!(status.is_client_error());
    assert!(hv.log.lock().unwrap().is_empty());
}

#[tokio::test]
async fn autostart_and_delete() {
    let hv = Hv::new(VmState::ShutOff);
    let on = Some(json!({ "on": true }));
    let (status, _) = call(app(hv.clone()), "PUT", "/api/v1/vms/haos/autostart", on).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    let (status, _) = call(app(hv.clone()), "DELETE", "/api/v1/vms/haos?keepDisks=true", None).await;
    assert_eq!(status, StatusCode::NO_CONTENT);
    assert_eq!(
        *hv.log.lock().unwrap(),
        ["autostart haos true", "delete haos true"]
    );
    *hv.state.lock().unwrap() = VmState::Running;
    let (status, body) = call(app(hv), "DELETE", "/api/v1/vms/haos", None).await;
    assert_eq!(status, StatusCode::CONFLICT);
    assert_eq!(body["code"], "vm_running");
}

#[tokio::test]
async fn refuses_visitors() {
    let app = without_session(app(Hv::new(VmState::Running)));
    let (status, _) = call(app, "GET", "/api/v1/vms", None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn create_checks_then_lists_the_machine_on_its_way() {
    let app = app(Hv::new(VmState::Running));
    let body = json!({
        "name": "debian", "vcpus": 2, "memoryMib": 2048, "diskGib": 20,
        "source": { "kind": "iso", "path": "isos/debian.iso" }, "network": "private"
    });
    let (status, _) = call(app.clone(), "POST", "/api/v1/vms", Some(body)).await;
    assert_eq!(status, StatusCode::ACCEPTED);
    let (_, list) = call(app.clone(), "GET", "/api/v1/vms", None).await;
    assert_eq!(
        list["creating"],
        json!([{ "name": "debian", "stage": "preparingDisk", "percent": null, "errorCode": null }])
    );
    let (status, _) = call(app, "DELETE", "/api/v1/vms/creations/debian", None).await;
    assert_eq!(
        status,
        StatusCode::NOT_FOUND,
        "only failed attempts can be dismissed"
    );
}

#[tokio::test]
async fn create_refuses_broken_rules() {
    let app = app(Hv::new(VmState::Running));
    let cases = [
        (
            json!({ "kind": "image", "image": "homeAssistant" }),
            "ha2",
            16,
            "vm_disk_out_of_range",
        ),
        (
            json!({ "kind": "image", "image": "homeAssistant" }),
            "haos",
            64,
            "vm_name_taken",
        ),
        (
            json!({ "kind": "iso", "path": "notes.txt" }),
            "debian",
            20,
            "vm_iso_invalid",
        ),
        (
            json!({ "kind": "iso", "path": "isos/x.iso" }),
            "bad name",
            20,
            "vm_name_invalid",
        ),
    ];
    for (source, name, disk, code) in cases {
        let body = json!({
            "name": name, "vcpus": 2, "memoryMib": 2048, "diskGib": disk,
            "source": source, "network": "home"
        });
        let (status, body) = call(app.clone(), "POST", "/api/v1/vms", Some(body)).await;
        assert!(status.is_client_error(), "{code}: {status}");
        assert_eq!(body["code"], code);
    }
}
