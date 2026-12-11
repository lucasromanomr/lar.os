use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::notifications::{Category, ChannelStore, Level, NewNotification};

use super::Delivery;

/// Use case: send a test message through one channel now, whatever its level,
/// whether it is on and the quiet hours, and say why it failed.
#[derive(Clone)]
pub struct TestChannel {
    store: Arc<dyn ChannelStore>,
    delivery: Delivery,
}

impl std::fmt::Debug for TestChannel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TestChannel").finish_non_exhaustive()
    }
}

impl TestChannel {
    pub fn new(store: Arc<dyn ChannelStore>, delivery: Delivery) -> Self {
        Self { store, delivery }
    }

    /// `channel_test_failed` (with the outside service's answer in `reason`)
    /// when it did not go through; `smtp_not_configured` for email without a mail server.
    pub async fn execute(&self, id: i64) -> Result<(), DomainError> {
        let channel = self.store.get(id).await?;
        let n = NewNotification::new(
            Category::System,
            Level::Info,
            "notification_test",
            "LarOS test notification",
        )
        .with("channel", channel.name.as_str());
        let message = self.delivery.word(&n).await;
        let settings = self.delivery.settings.load().await?;
        match self.delivery.send(&channel.target, &n, &message, &settings).await {
            Err(e @ DomainError::Rule { .. }) => Err(e),
            Err(e) => {
                let reason = e.to_string();
                Err(
                    DomainError::unavailable_rule("channel_test_failed", format!("test not sent: {reason}"))
                        .with("reason", reason),
                )
            }
            Ok(()) => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::Ordering;

    use super::super::fakes::{World, channel};
    use super::*;

    #[tokio::test]
    async fn sends_even_when_the_channel_is_off() {
        let w = World::new();
        let c = w
            .channels
            .add(&channel("Hook", w.webhook(), Level::Critical))
            .await
            .unwrap();
        w.channels
            .update(
                c.id,
                &lar_domain::notifications::ChannelPatch {
                    enabled: Some(false),
                    ..Default::default()
                },
            )
            .await
            .unwrap();
        TestChannel::new(w.channels.clone(), w.delivery())
            .execute(c.id)
            .await
            .unwrap();
        assert_eq!(w.hooks.sent(), ["hooks.example.com: [notification_test] Hook"]);
    }

    #[tokio::test]
    async fn explains_failures() {
        let w = World::new();
        let mail = w
            .channels
            .add(&channel("Mail", w.email(), Level::Info))
            .await
            .unwrap();
        let test = TestChannel::new(w.channels.clone(), w.delivery());
        let e = test.execute(mail.id).await.unwrap_err();
        assert!(
            matches!(
                e,
                DomainError::Rule {
                    code: "smtp_not_configured",
                    ..
                }
            ),
            "{e:?}"
        );
        w.with_smtp().await;
        w.mail.fail.store(true, Ordering::SeqCst);
        let e = test.execute(mail.id).await.unwrap_err();
        match e {
            DomainError::Rule { code, params, .. } => {
                assert_eq!(code, "channel_test_failed");
                assert!(params[0].1.contains("535"));
            }
            other => panic!("{other:?}"),
        }
    }
}
