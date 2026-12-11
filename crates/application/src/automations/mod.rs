//! Automation use cases: manage the list, run one now, and the once-a-minute check that runs
//! the ones that are due.

mod add_automation;
mod apps_bridge;
mod check_automations;
#[cfg(test)]
mod fakes;
mod list_automations;
mod remove_automation;
mod run_automation;
mod runner;
mod update_automation;

pub use add_automation::{AddAutomation, MAX_AUTOMATIONS};
pub use apps_bridge::AppsBridge;
pub use check_automations::CheckAutomations;
pub use list_automations::ListAutomations;
pub use remove_automation::RemoveAutomation;
pub use run_automation::RunAutomation;
pub use runner::Runner;
pub use update_automation::UpdateAutomation;
