//! A machine as libvirt reports it, and the rules for acting on it.

use super::VmName;
use crate::DomainError;

/// What a machine is doing now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmState {
    Running,
    Paused,
    ShutOff,
    /// The guest crashed or QEMU died; it can be started again.
    Crashed,
    /// Starting, shutting down or another passing state.
    Busy,
}

/// One virtual machine.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vm {
    pub name: VmName,
    pub uuid: String,
    pub state: VmState,
    pub vcpus: u32,
    /// Memory given to the guest, in MiB.
    pub memory_mib: u64,
    /// Starts when the server starts.
    pub autostart: bool,
}

/// A change to a machine's power.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerAction {
    /// Boot it, or resume it when paused.
    Start,
    /// Ask the guest to power off (ACPI), like pressing the power button.
    Shutdown,
    /// Cut it off at once, like pulling the cord.
    ForceOff,
    /// Ask the guest to reboot.
    Restart,
}

/// Whether `action` fits a machine in `state`. Starting a running machine is
/// `vm_already_running`; stopping or restarting one that is off is
/// `vm_not_running`. A busy machine can still be forced off.
pub fn check_power(name: &VmName, state: VmState, action: PowerAction) -> Result<(), DomainError> {
    let off = matches!(state, VmState::ShutOff | VmState::Crashed);
    match action {
        PowerAction::Start if state == VmState::Running => Err(DomainError::conflict(
            "vm_already_running",
            format!("machine {name} is already running"),
        )
        .with("name", name)),
        PowerAction::Shutdown | PowerAction::ForceOff | PowerAction::Restart if off => {
            Err(DomainError::conflict("vm_not_running", format!("machine {name} is off")).with("name", name))
        }
        _ => Ok(()),
    }
}

/// A machine can be deleted only when it is off (`vm_running`), so its disks
/// are never pulled from under a live guest.
pub fn check_delete(vm: &Vm) -> Result<(), DomainError> {
    if matches!(vm.state, VmState::ShutOff | VmState::Crashed) {
        return Ok(());
    }
    Err(DomainError::conflict(
        "vm_running",
        format!("shut machine {} down before deleting it", vm.name),
    )
    .with("name", &vm.name))
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn name() -> VmName {
        VmName::parse("haos").unwrap()
    }

    #[test]
    fn start_only_when_not_running() {
        assert!(check_power(&name(), VmState::ShutOff, PowerAction::Start).is_ok());
        assert!(check_power(&name(), VmState::Paused, PowerAction::Start).is_ok());
        let e = check_power(&name(), VmState::Running, PowerAction::Start).unwrap_err();
        assert_eq!(e.code(), Some("vm_already_running"));
    }

    #[test]
    fn stop_and_restart_only_when_on() {
        for action in [PowerAction::Shutdown, PowerAction::ForceOff, PowerAction::Restart] {
            assert!(check_power(&name(), VmState::Running, action).is_ok());
            let e = check_power(&name(), VmState::Crashed, action).unwrap_err();
            assert_eq!(e.code(), Some("vm_not_running"));
        }
        assert!(check_power(&name(), VmState::Busy, PowerAction::ForceOff).is_ok());
    }

    #[test]
    fn delete_only_when_off() {
        let mut vm = Vm {
            name: name(),
            uuid: "u".into(),
            state: VmState::Running,
            vcpus: 2,
            memory_mib: 2048,
            autostart: false,
        };
        assert_eq!(check_delete(&vm).unwrap_err().code(), Some("vm_running"));
        vm.state = VmState::ShutOff;
        assert!(check_delete(&vm).is_ok());
    }
}
