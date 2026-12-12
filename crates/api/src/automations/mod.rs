//! Routes of `/api/v1/automations`: list, create, rename or switch, delete and run now.

mod add;
mod dto;
mod list;
mod remove;
mod run;
mod update;

use axum::Router;
use axum::routing::{get, patch, post};
use lar_application::automations::{
    AddAutomation, ListAutomations, RemoveAutomation, RunAutomation, UpdateAutomation,
};

pub use dto::{
    ArchiveRuleDto, AutomationActionDto, AutomationDto, AutomationOutcomeDto, AutomationTriggerDto,
    NewAutomationDto,
};
pub use update::AutomationPatchDto;

/// Use cases of the automations feature.
#[derive(Debug, Clone)]
pub struct AutomationsState {
    pub list: ListAutomations,
    pub add: AddAutomation,
    pub update: UpdateAutomation,
    pub remove: RemoveAutomation,
    pub run: RunAutomation,
}

/// Routes under `/api/v1/automations` (admins only, like every route members are not given).
pub fn routes(state: AutomationsState) -> Router {
    Router::new()
        .route("/", get(list::handle).post(add::handle))
        .route("/{id}", patch(update::handle).delete(remove::handle))
        .route("/{id}/run", post(run::handle))
        .with_state(state)
}
