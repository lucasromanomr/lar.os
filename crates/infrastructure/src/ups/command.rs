//! Runs NUT's tools, `systemctl` and `apt-get`; a missing one has its own rule.

use std::ffi::OsStr;
use std::time::Duration;

use lar_domain::DomainError;

use crate::command::{self, Ran};

/// Runs `program`; a missing program is `ups_nut_missing`, past `limit` the child is killed.
pub(super) async fn output<I, S>(program: &str, args: I, limit: Duration) -> Result<Ran, DomainError>
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    command::output("nut", program, args, limit)
        .await
        .map_err(|e| match e {
            DomainError::Unavailable(_) => {
                DomainError::unavailable_rule("ups_nut_missing", "NUT is not installed")
            }
            other => other,
        })
}
