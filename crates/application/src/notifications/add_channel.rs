use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{Channel, ChannelStore, NewChannel};

/// Most channels one server keeps; every event goes through all of them.
const MAX_CHANNELS: usize = 20;

/// Use case: save a new channel, enabled.
#[derive(Clone)]
pub struct AddChannel {
    store: Arc<dyn ChannelStore>,
}

impl std::fmt::Debug for AddChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddChannel").finish_non_exhaustive()
    }
}

impl AddChannel {
    pub fn new(store: Arc<dyn ChannelStore>) -> Self {
        Self { store }
    }

    /// `channel_limit` past [`MAX_CHANNELS`].
    pub async fn execute(&self, channel: NewChannel) -> Result<Channel, DomainError> {
        // shortcut: count then insert is not atomic; two racing adds can pass 20 by one.
        if self.store.list().await?.len() >= MAX_CHANNELS {
            return Err(
                DomainError::conflict("channel_limit", "at most 20 channels").with("max", MAX_CHANNELS)
            );
        }
        self.store.add(&channel).await
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::notifications::Level;

    use super::super::fakes::{World, channel};
    use super::*;

    #[tokio::test]
    async fn stops_at_the_limit() {
        let w = World::new();
        let add = AddChannel::new(w.channels.clone());
        for i in 0..MAX_CHANNELS {
            add.execute(channel(&format!("c{i}"), w.webhook(), Level::Info))
                .await
                .unwrap();
        }
        let e = add
            .execute(channel("one more", w.webhook(), Level::Info))
            .await
            .unwrap_err();
        assert!(
            matches!(
                e,
                DomainError::Rule {
                    code: "channel_limit",
                    ..
                }
            ),
            "{e:?}"
        );
    }
}
