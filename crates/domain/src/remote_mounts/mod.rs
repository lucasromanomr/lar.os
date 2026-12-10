//! Remote mounts: SMB and NFS shares of other machines (a NAS, another PC)
//! mounted under `<files root>/Volumes/<name>` so they show up in Files.
//!
//! Every user value is validated here, and the `mount` command line is built
//! by pure functions ([`mount_source`], [`mount_options`]) so no value can
//! smuggle an extra mount option in.

mod host;
mod kind;
mod mount_name;
mod mount_table;
mod mounter;
mod options;
mod remote_mount;
mod repository;
mod secret;
mod share_browser;
mod share_path;
mod spec;
mod status;

pub use host::Host;
pub use kind::{NfsVersion, ShareKind, SmbVersion};
pub use mount_name::MountName;
pub use mount_table::MountTable;
pub use mounter::NetworkMounter;
pub use options::{mount_options, mount_source};
pub use remote_mount::{RemoteMount, RemoteMountId};
pub use repository::RemoteMountRepository;
pub use secret::{Secret, SmbUsername};
pub use share_browser::ShareBrowser;
pub use share_path::SharePath;
pub use spec::{Protocol, RemoteMountInput, RemoteMountPatch, RemoteMountSpec, SmbLogin};
pub use status::MountStatus;

use crate::DomainError;

/// Accepts a user value for a field that ends up in a mount source, a mount
/// option or a credentials file: no control characters (newline, NUL), no
/// `,` and no `=` when `option_safe`, and never a leading `-`.
fn check_plain(field: &str, value: &str, max_chars: usize, option_safe: bool) -> Result<(), DomainError> {
    let invalid = |why: &str| Err(DomainError::Invalid(format!("{field} {why}")));
    if value.is_empty() {
        return invalid("must not be empty");
    }
    if value.chars().count() > max_chars {
        return invalid(&format!("must have at most {max_chars} characters"));
    }
    if value.chars().any(char::is_control) {
        return invalid("must not contain control characters");
    }
    if value.starts_with('-') {
        return invalid("must not start with '-'");
    }
    if option_safe && value.contains([',', '=']) {
        return invalid("must not contain ',' or '='");
    }
    Ok(())
}
