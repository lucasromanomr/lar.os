//! Factory reset: check the password, stage the backup-and-erase for the next
//! start, take the apps' containers down and restart the server.

mod factory_reset;

#[cfg(test)]
mod factory_reset_tests;
#[cfg(test)]
mod fakes;

pub use factory_reset::{FactoryReset, FactoryResetPorts, PendingReset};
