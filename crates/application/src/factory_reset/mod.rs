//! Factory reset: check the password, stage the backup-and-erase for the next
//! start, take the apps' containers down and restart the server.

mod start_factory_reset;

#[cfg(test)]
mod fakes;
#[cfg(test)]
mod start_factory_reset_tests;

pub use start_factory_reset::{FactoryReset, FactoryResetPorts, PendingReset};
