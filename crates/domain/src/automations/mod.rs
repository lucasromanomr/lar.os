//! Automations: "when this happens, do that". A trigger (a time of day, a period, a reading
//! above a limit, an app that stopped) and one action (tell the owner, start, stop or restart an app).

mod action;
mod app_control;
mod archive;
mod automation;
mod automation_store;
mod readings;
mod trigger;
mod watch;

pub use action::Action;
pub use app_control::AppControl;
pub use archive::{ArchiveCounts, ArchiveRule, Archiver};
pub use automation::{Automation, AutomationName, AutomationPatch, NewAutomation, Outcome};
pub use automation_store::AutomationStore;
pub use readings::Readings;
pub use trigger::{Metric, Trigger, Weekdays};
pub use watch::{Moment, Watch};
