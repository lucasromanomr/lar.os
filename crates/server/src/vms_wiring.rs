//! Builds the virtual machines feature: libvirt through `virsh`, with the
//! disks LarOS makes under `<LAR_DATA_DIR>/vms`.

use std::path::Path;
use std::sync::Arc;

use lar_api::vms::VmsState;
use lar_application::vms::{ChangeVmPower, DeleteVm, GetVms, SetVmAutostart};
use lar_domain::vms::Hypervisor;
use lar_infrastructure::vms::VirshHypervisor;

/// The use cases of `/api/v1/vms`.
pub fn build(data_dir: &Path) -> VmsState {
    let hv: Arc<dyn Hypervisor> = Arc::new(VirshHypervisor::new(data_dir.join("vms")));
    VmsState {
        get: GetVms::new(hv.clone()),
        power: ChangeVmPower::new(hv.clone()),
        autostart: SetVmAutostart::new(hv.clone()),
        delete: DeleteVm::new(hv),
    }
}
