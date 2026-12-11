//! The machines being made right now, shared by the create job and the list.

use std::sync::Mutex;

use lar_domain::vms::{CreationStage, VmCreation, VmName};

/// In memory only: a restart forgets machines that were half made (their
/// files are cleaned up by the next try or by hand).
#[derive(Debug, Default)]
pub struct CreationBoard {
    entries: Mutex<Vec<VmCreation>>,
}

impl CreationBoard {
    fn with<R>(&self, f: impl FnOnce(&mut Vec<VmCreation>) -> R) -> R {
        // A poisoned lock only means a panic elsewhere; the list is still usable.
        let mut entries = self.entries.lock().unwrap_or_else(|p| p.into_inner());
        f(&mut entries)
    }

    /// Adds `name` at its first stage; `false` when it is already on the board.
    pub fn begin(&self, name: &VmName, stage: CreationStage) -> bool {
        self.with(|e| {
            if e.iter().any(|c| &c.name == name) {
                return false;
            }
            e.push(VmCreation {
                name: name.clone(),
                stage,
            });
            true
        })
    }

    /// Moves `name` to `stage`.
    pub fn set(&self, name: &VmName, stage: CreationStage) {
        self.with(|e| {
            e.iter_mut()
                .filter(|c| &c.name == name)
                .for_each(|c| c.stage = stage)
        });
    }

    /// Takes `name` off the board (made, or dismissed).
    pub fn finish(&self, name: &VmName) {
        self.with(|e| e.retain(|c| &c.name != name));
    }

    /// Takes off a failed entry; `false` when there is none for `name`.
    pub fn dismiss(&self, name: &VmName) -> bool {
        self.with(|e| {
            let before = e.len();
            e.retain(|c| !(&c.name == name && matches!(c.stage, CreationStage::Failed { .. })));
            e.len() != before
        })
    }

    /// Everything on the board, oldest first.
    pub fn list(&self) -> Vec<VmCreation> {
        self.with(|e| e.clone())
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn tracks_and_dismisses_only_failures() {
        let board = CreationBoard::default();
        let name = VmName::parse("haos").unwrap();
        assert!(board.begin(&name, CreationStage::PreparingDisk));
        assert!(!board.begin(&name, CreationStage::PreparingDisk));
        assert!(!board.dismiss(&name));
        board.set(
            &name,
            CreationStage::Failed {
                code: "vm_create_failed",
            },
        );
        assert!(board.dismiss(&name));
        assert!(board.list().is_empty());
    }
}
