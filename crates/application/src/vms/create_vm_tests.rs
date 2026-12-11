//! `CreateVm` against an in-memory hypervisor and storage; the background
//! task is kept and run by the test.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::apps::{BackgroundTask, TaskRunner};
use lar_domain::files::RelativePath;
use lar_domain::vms::{
    CreationStage, HostArch, ProgressFn, ReadyImage, VmName, VmNetwork, VmSource, VmSpec, VmState, VmStorage,
};

use super::fakes::FakeHypervisor;
use super::{CreateVm, CreationBoard, GetVms};

#[derive(Default)]
struct Storage {
    fail: bool,
    calls: Mutex<Vec<String>>,
}

#[async_trait]
impl VmStorage for Storage {
    async fn iso(&self, path: &RelativePath) -> Result<PathBuf, DomainError> {
        Ok(PathBuf::from("/DATA").join(path.as_str()))
    }
    async fn blank_disk(&self, name: &VmName, gib: u32) -> Result<PathBuf, DomainError> {
        self.calls.lock().unwrap().push(format!("blank {name} {gib}"));
        Ok(PathBuf::from(format!("/vms/{name}/disk.qcow2")))
    }
    async fn image_disk(
        &self,
        name: &VmName,
        _: ReadyImage,
        _: &HostArch,
        gib: u32,
        progress: ProgressFn<'_>,
        unpacking: &(dyn Fn() + Send + Sync),
    ) -> Result<PathBuf, DomainError> {
        progress(Some(50));
        unpacking();
        if self.fail {
            return Err(DomainError::invalid("vm_image_download_failed", "offline"));
        }
        self.calls.lock().unwrap().push(format!("image {name} {gib}"));
        Ok(PathBuf::from(format!("/vms/{name}/disk.qcow2")))
    }
    async fn discard(&self, name: &VmName) {
        self.calls.lock().unwrap().push(format!("discard {name}"));
    }
}

#[derive(Default)]
struct Runner(Mutex<Vec<BackgroundTask>>);

impl TaskRunner for Runner {
    fn spawn(&self, task: BackgroundTask) {
        self.0.lock().unwrap().push(task);
    }
}

impl Runner {
    async fn run_all(&self) {
        let tasks: Vec<_> = self.0.lock().unwrap().drain(..).collect();
        for task in tasks {
            task.await;
        }
    }
}

struct World {
    hv: Arc<FakeHypervisor>,
    storage: Arc<Storage>,
    board: Arc<CreationBoard>,
    runner: Arc<Runner>,
    create: CreateVm,
}

fn world(fail: bool) -> World {
    let hv = Arc::new(FakeHypervisor::with_vm("other", VmState::Running));
    let storage = Arc::new(Storage {
        fail,
        ..Storage::default()
    });
    let board = Arc::new(CreationBoard::default());
    let runner = Arc::new(Runner::default());
    let create = CreateVm::new(hv.clone(), storage.clone(), board.clone(), runner.clone());
    World {
        hv,
        storage,
        board,
        runner,
        create,
    }
}

fn spec(name: &str, source: VmSource) -> VmSpec {
    VmSpec {
        name: VmName::parse(name).unwrap(),
        vcpus: 2,
        memory_mib: 2048,
        disk_gib: 32,
        source,
        network: VmNetwork::Home,
    }
}

#[tokio::test]
async fn makes_a_home_assistant_machine_in_the_background() {
    let w = world(false);
    w.create
        .execute(spec("haos", VmSource::Image(ReadyImage::HomeAssistant)))
        .await
        .unwrap();
    let listed = GetVms::new(w.hv.clone(), w.board.clone())
        .execute()
        .await
        .unwrap();
    assert_eq!(
        listed.creating[0].stage,
        CreationStage::Downloading { percent: None }
    );
    w.runner.run_all().await;
    assert!(w.board.list().is_empty());
    assert_eq!(*w.storage.calls.lock().unwrap(), ["image haos 32"]);
    assert_eq!(*w.hv.calls.lock().unwrap(), ["create haos Home cdrom=false"]);
}

#[tokio::test]
async fn an_iso_gets_an_empty_disk_and_a_cd_drive() {
    let w = world(false);
    let iso = VmSource::Iso(RelativePath::parse("isos/debian.iso").unwrap());
    w.create.execute(spec("debian", iso)).await.unwrap();
    w.runner.run_all().await;
    assert_eq!(*w.storage.calls.lock().unwrap(), ["blank debian 32"]);
    assert_eq!(*w.hv.calls.lock().unwrap(), ["create debian Home cdrom=true"]);
}

#[tokio::test]
async fn a_failure_cleans_up_and_stays_on_the_list() {
    let w = world(true);
    w.create
        .execute(spec("haos", VmSource::Image(ReadyImage::HomeAssistant)))
        .await
        .unwrap();
    w.runner.run_all().await;
    assert_eq!(*w.storage.calls.lock().unwrap(), ["discard haos"]);
    assert_eq!(
        w.board.list()[0].stage,
        CreationStage::Failed {
            code: "vm_image_download_failed"
        }
    );
    assert!(w.hv.calls.lock().unwrap().is_empty());
}

#[tokio::test]
async fn refuses_a_used_name_before_starting_anything() {
    let w = world(false);
    let e = w
        .create
        .execute(spec("other", VmSource::Image(ReadyImage::HomeAssistant)))
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some("vm_name_taken"));
    assert!(w.board.list().is_empty());
    assert!(w.runner.0.lock().unwrap().is_empty());
}
