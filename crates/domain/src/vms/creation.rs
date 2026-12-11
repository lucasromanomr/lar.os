//! A machine being made in the background, as the list shows it.

use super::VmName;

/// Where the making of a machine is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CreationStage {
    /// Fetching a ready image; `percent` is known once the size is.
    Downloading { percent: Option<u8> },
    /// Unpacking and sizing the downloaded image.
    Unpacking,
    /// Making an empty disk.
    PreparingDisk,
    /// Registering the machine and booting it.
    Starting,
    /// It did not work; `code` says why (a rule code, or `vm_create_failed`).
    Failed { code: &'static str },
}

/// One machine on its way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VmCreation {
    pub name: VmName,
    pub stage: CreationStage,
}
