//! SSH access to the server: whether the OpenSSH server runs and whether it
//! takes connections only from the tailnet (`docs/features/ssh.md`).

mod plan;
mod ssh_service;
mod status;

pub use plan::{SshStep, plan_ssh_change};
pub use ssh_service::SshService;
pub use status::{SshSettings, SshStatus};
