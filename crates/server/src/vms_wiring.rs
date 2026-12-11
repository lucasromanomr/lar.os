//! Builds the virtual machines feature: libvirt through `virsh`, disks under
//! `LAR_VMS_DIR`, installers from the files root, creation in the background,
//! screens over the loopback VNC port.

use std::sync::Arc;

use lar_api::vms::VmsState;
use lar_application::vms::{
    ChangeVmPower, CreateVm, CreationBoard, DeleteVm, DismissVmCreation, GetVms, OpenVmConsole,
    SetVmAutostart,
};
use lar_domain::vms::Hypervisor;
use lar_infrastructure::apps::TokioTaskRunner;
use lar_infrastructure::vms::{LocalVmStorage, TcpConsoleDialer, VirshHypervisor};
use tokio_util::sync::CancellationToken;

use crate::config::Config;

/// The use cases of `/api/v1/vms`.
pub fn build(config: &Config, shutdown: &CancellationToken) -> anyhow::Result<VmsState> {
    let hv: Arc<dyn Hypervisor> = Arc::new(VirshHypervisor::new(config.vms_dir.clone()));
    let storage = Arc::new(LocalVmStorage::open(config.vms_dir.clone(), &config.files_root)?);
    let board = Arc::new(CreationBoard::default());
    let runner = Arc::new(TokioTaskRunner::new(shutdown.child_token()));
    Ok(VmsState {
        get: GetVms::new(hv.clone(), board.clone()),
        create: CreateVm::new(hv.clone(), storage, board.clone(), runner),
        dismiss: DismissVmCreation::new(board),
        power: ChangeVmPower::new(hv.clone()),
        autostart: SetVmAutostart::new(hv.clone()),
        delete: DeleteVm::new(hv.clone()),
        console: OpenVmConsole::new(hv, Arc::new(TcpConsoleDialer)),
    })
}
