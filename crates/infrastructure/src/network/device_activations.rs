use futures_util::StreamExt;
use lar_domain::DomainError;
use tokio::sync::watch;
use tokio_util::sync::CancellationToken;
use zbus::message::{Message, Type};
use zbus::{MatchRule, MessageStream};

use super::nm_bus::{IFACE_DEVICE, NM, NmBus, map_err};
use super::nm_mapping::DEVICE_ACTIVATED;

/// Tells when any NetworkManager device finishes connecting, so the saved
/// primary link can be put back on it.
///
/// Concurrency: zbus stops reading the bus socket while a subscription queue is
/// full, which would also stall every method reply on the shared connection.
/// Docker's veth devices can emit bursts of state changes, and the consumer makes
/// D-Bus calls of its own, so a separate task drains the signals at all times and
/// folds them into a `watch` counter: many activations during one re-apply
/// collapse into a single wake-up.
#[derive(Debug)]
pub struct DeviceActivations {
    seen: watch::Receiver<u64>,
}

impl DeviceActivations {
    /// Subscribes and starts the draining task, which ends with `cancel` or the bus.
    pub async fn subscribe(bus: &NmBus, cancel: CancellationToken) -> Result<Self, DomainError> {
        let conn = bus.connection().await?;
        let rule = MatchRule::builder()
            .msg_type(Type::Signal)
            .sender(NM)
            .interface(IFACE_DEVICE)
            .member("StateChanged")
            .build()
            .map_err(map_err)?;
        let mut stream = MessageStream::for_match_rule(rule, conn, None)
            .await
            .map_err(map_err)?;
        let (tx, seen) = watch::channel(0u64);
        tokio::spawn(async move {
            loop {
                tokio::select! {
                    () = cancel.cancelled() => break,
                    msg = stream.next() => match msg {
                        None => break,
                        Some(Ok(msg)) if is_activation(&msg) => {
                            tx.send_modify(|n| *n = n.wrapping_add(1));
                        }
                        Some(_) => {}
                    },
                }
            }
            // Dropping `tx` ends `next` for the consumer.
        });
        Ok(Self { seen })
    }

    /// Waits for activations since the last call. `None` once the source has ended.
    pub async fn next(&mut self) -> Option<()> {
        self.seen.changed().await.ok()
    }
}

/// `StateChanged(new, old, reason)` with `new` = activated.
fn is_activation(msg: &Message) -> bool {
    matches!(
        msg.body().deserialize::<(u32, u32, u32)>(),
        Ok((DEVICE_ACTIVATED, _, _))
    )
}
