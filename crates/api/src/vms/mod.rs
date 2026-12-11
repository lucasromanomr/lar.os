//! Routes under `/api/v1/vms`: the host's support for virtual machines, the
//! machines and their power (`docs/features/virtual-machines.md`).

mod autostart;
mod delete;
mod list;
mod power;

use axum::Router;
use axum::routing::{delete as delete_route, get, post, put};
use lar_application::vms::{ChangeVmPower, DeleteVm, GetVms, SetVmAutostart};
use lar_domain::DomainError;
use lar_domain::vms::VmName;

pub use autostart::VmAutostartDto;
pub use list::{VmDto, VmStateDto, VmSupportDto, VmsDto};
pub use power::{VmPowerActionDto, VmPowerDto};

/// Use cases of the virtual machines feature.
#[derive(Debug, Clone)]
pub struct VmsState {
    pub get: GetVms,
    pub power: ChangeVmPower,
    pub autostart: SetVmAutostart,
    pub delete: DeleteVm,
}

/// Routes under `/api/v1/vms`.
pub fn routes(state: VmsState) -> Router {
    Router::new()
        .route("/", get(list::handle))
        .route("/{name}", delete_route(delete::handle))
        .route("/{name}/power", post(power::handle))
        .route("/{name}/autostart", put(autostart::handle))
        .with_state(state)
}

/// The machine name from the path, checked against the naming rule.
fn name(raw: &str) -> Result<VmName, DomainError> {
    VmName::parse(raw)
}
