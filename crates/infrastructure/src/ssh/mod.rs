//! Adapter of the SSH feature: the OpenSSH server through `systemctl` and a
//! rule file LarOS owns in `sshd`'s configuration directory.

mod command;
mod system_ssh;
mod tailnet_rule;

pub use system_ssh::SystemSsh;
