use std::collections::HashMap;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::network::{ChangeGuard, Checkpoint, InterfaceName};
use zbus::{ObjectPath, OwnedObjectPath};

use super::nm_bus::{NM, NM_PATH, NmBus, map_err};

// NMCheckpointCreateFlags: a rollback also removes profiles and devices added after it.
const DELETE_NEW_CONNECTIONS: u32 = 0x2;
const DISCONNECT_NEW_DEVICES: u32 = 0x4;

/// `ChangeGuard` over NetworkManager checkpoints. The rollback timer runs inside
/// NetworkManager, so it fires even if this process dies.
#[derive(Debug, Clone, Default)]
pub struct NetworkManagerCheckpoints {
    bus: NmBus,
}

impl NetworkManagerCheckpoints {
    pub fn new(bus: NmBus) -> Self {
        Self { bus }
    }
}

fn checkpoint_path(checkpoint: &Checkpoint) -> Result<ObjectPath<'_>, DomainError> {
    ObjectPath::try_from(checkpoint.0.as_str()).map_err(map_err)
}

#[async_trait]
impl ChangeGuard for NetworkManagerCheckpoints {
    async fn create(
        &self,
        devices: &[InterfaceName],
        rollback_after: Duration,
    ) -> Result<Checkpoint, DomainError> {
        let mut paths: Vec<OwnedObjectPath> = Vec::with_capacity(devices.len());
        for name in devices {
            paths.push(self.bus.device_by_name(name.as_str()).await?);
        }
        let timeout = u32::try_from(rollback_after.as_secs()).unwrap_or(u32::MAX);
        let flags = checkpoint_flags(paths.is_empty());
        let path: OwnedObjectPath = self
            .bus
            .call(NM_PATH, NM, "CheckpointCreate", &(paths, timeout, flags))
            .await
            .map_err(|e| match e {
                // NetworkManager allows one checkpoint per device: an older one (maybe
                // left by a previous run of LarOS) is still counting down.
                DomainError::Invalid(_) => DomainError::Conflict(
                    "another network change is still pending; try again in a minute".into(),
                ),
                other => other,
            })?;
        Ok(Checkpoint(path.as_str().to_owned()))
    }

    async fn confirm(&self, checkpoint: &Checkpoint) -> Result<(), DomainError> {
        self.bus
            .call_unit(NM_PATH, NM, "CheckpointDestroy", &(checkpoint_path(checkpoint)?,))
            .await
            .map_err(gone)
    }

    async fn rollback(&self, checkpoint: &Checkpoint) -> Result<(), DomainError> {
        let _per_device: HashMap<String, u32> = self
            .bus
            .call(
                NM_PATH,
                NM,
                "CheckpointRollback",
                &(checkpoint_path(checkpoint)?,),
            )
            .await
            .map_err(gone)?;
        Ok(())
    }
}

/// NetworkManager refuses `DISCONNECT_NEW_DEVICES` unless the checkpoint covers
/// every device (an empty list).
fn checkpoint_flags(all_devices: bool) -> u32 {
    if all_devices {
        DELETE_NEW_CONNECTIONS | DISCONNECT_NEW_DEVICES
    } else {
        DELETE_NEW_CONNECTIONS
    }
}

/// A checkpoint NetworkManager no longer knows was already rolled back or destroyed.
fn gone(e: DomainError) -> DomainError {
    match e {
        DomainError::Invalid(_) => DomainError::NotFound("checkpoint".into()),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_devices_are_disconnected_only_for_a_full_checkpoint() {
        assert_eq!(checkpoint_flags(true), 0x6);
        assert_eq!(checkpoint_flags(false), DELETE_NEW_CONNECTIONS);
    }
}
