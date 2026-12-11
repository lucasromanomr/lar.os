//! Routes under `/api/v1/vms`: the host's support for virtual machines, the
//! machines, their power and their screen (`docs/features/virtual-machines.md`).

mod autostart;
mod console;
mod create;
mod delete;
mod dismiss;
mod list;
mod power;

use axum::Router;
use axum::routing::{delete as delete_route, get, post, put};
use lar_application::vms::{
    ChangeVmPower, CreateVm, DeleteVm, DismissVmCreation, GetVms, OpenVmConsole, SetVmAutostart,
};
use lar_domain::DomainError;
use lar_domain::vms::VmName;

pub use autostart::VmAutostartDto;
pub use create::{CreateVmDto, ReadyImageDto, VmNetworkDto, VmSourceDto};
pub use list::{VmCreationDto, VmCreationStageDto, VmDto, VmStateDto, VmSupportDto, VmsDto};
pub use power::{VmPowerActionDto, VmPowerDto};

/// Use cases of the virtual machines feature.
#[derive(Debug, Clone)]
pub struct VmsState {
    pub get: GetVms,
    pub create: CreateVm,
    pub dismiss: DismissVmCreation,
    pub power: ChangeVmPower,
    pub autostart: SetVmAutostart,
    pub delete: DeleteVm,
    pub console: OpenVmConsole,
}

/// Routes under `/api/v1/vms`.
pub fn routes(state: VmsState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(create::handle))
        .route("/creations/{name}", delete_route(dismiss::handle))
        .route("/{name}", delete_route(delete::handle))
        .route("/{name}/power", post(power::handle))
        .route("/{name}/autostart", put(autostart::handle))
        .route("/{name}/console", get(console::handle))
        .with_state(state)
}

/// The machine name from the path, checked against the naming rule.
fn name(raw: &str) -> Result<VmName, DomainError> {
    VmName::parse(raw)
}
