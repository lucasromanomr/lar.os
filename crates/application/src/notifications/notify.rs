use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::auth::Clock;
use lar_domain::notifications::{
    Channel, ChannelStore, DeliverySettings, DeliverySettingsStore, MailSender, Message, MessageRenderer,
    NewNotification, Notification, NotificationStore, Notifier, Target, WebhookSender,
};
use lar_domain::power::LocalOffset;
use lar_domain::settings::SettingsStore;
use time::OffsetDateTime;

/// Everything that sends a notification out of the server, shared by [`Notify`]
/// and [`super::TestChannel`].
#[derive(Clone)]
pub struct Delivery {
    pub settings: Arc<dyn DeliverySettingsStore>,
    /// Gives the server's language, which outgoing messages are worded in.
    pub server_settings: Arc<dyn SettingsStore>,
    pub renderer: Arc<dyn MessageRenderer>,
    pub mail: Arc<dyn MailSender>,
    pub webhooks: Arc<dyn WebhookSender>,
}

impl std::fmt::Debug for Delivery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Delivery").finish_non_exhaustive()
    }
}

impl Delivery {
    /// Words `n` in the server's language (English if the settings cannot be read).
    pub async fn word(&self, n: &NewNotification) -> Message {
        let language = self
            .server_settings
            .load()
            .await
            .map(|s| s.language)
            .unwrap_or_default();
        self.renderer.render(n, language)
    }

    /// Sends one worded notification through one channel's target.
    pub async fn send(
        &self,
        target: &Target,
        n: &NewNotification,
        message: &Message,
        settings: &DeliverySettings,
    ) -> Result<(), DomainError> {
        match target {
            Target::Email { to } => {
                let smtp = settings.smtp.as_ref().ok_or_else(|| {
                    DomainError::conflict("smtp_not_configured", "set up a mail server before sending email")
                })?;
                self.mail.send(smtp, to, message).await
            }
            Target::Webhook { .. } | Target::Telegram { .. } => self.webhooks.send(target, n, message).await,
        }
    }
}

/// Use case: record an event for the center and send it to every enabled
/// channel that wants its level, unless quiet hours hold it back. Sending
/// failures are logged and never undo the record.
#[derive(Clone)]
pub struct Notify {
    store: Arc<dyn NotificationStore>,
    channels: Arc<dyn ChannelStore>,
    delivery: Delivery,
    clock: Arc<dyn Clock>,
    offset: Arc<dyn LocalOffset>,
}

impl std::fmt::Debug for Notify {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Notify").finish_non_exhaustive()
    }
}

impl Notify {
    pub fn new(
        store: Arc<dyn NotificationStore>,
        channels: Arc<dyn ChannelStore>,
        delivery: Delivery,
        clock: Arc<dyn Clock>,
        offset: Arc<dyn LocalOffset>,
    ) -> Self {
        Self {
            store,
            channels,
            delivery,
            clock,
            offset,
        }
    }

    /// Records `n`, then sends it out. Returns the record; how many channels
    /// failed shows only in the log.
    pub async fn execute(&self, n: NewNotification) -> Result<Notification, DomainError> {
        let saved = self.store.add(&n, self.clock.now()).await?;
        tracing::info!(category = n.category.as_str(), level = n.level.as_str(), code = %n.code, "{}", n.message);
        let channels = self.channels.list().await?;
        let wanted: Vec<Channel> = channels.into_iter().filter(|c| c.wants(n.level)).collect();
        if wanted.is_empty() {
            return Ok(saved);
        }
        let settings = self.delivery.settings.load().await?;
        if let Some(quiet) = settings.quiet_hours
            && quiet.holds(self.local_minute().await, n.level)
        {
            tracing::debug!(code = %n.code, "quiet hours: not sent to channels");
            return Ok(saved);
        }
        let message = self.delivery.word(&n).await;
        for channel in &wanted {
            if let Err(e) = self.delivery.send(&channel.target, &n, &message, &settings).await {
                tracing::warn!(channel = %channel.name, kind = channel.target.kind(), error = %e, "notification not sent");
            }
        }
        Ok(saved)
    }

    /// Minutes since local midnight; UTC when the offset cannot be read.
    async fn local_minute(&self) -> u16 {
        let offset = self.offset.offset().await.unwrap_or(time::UtcOffset::UTC);
        let now = OffsetDateTime::from(self.clock.now()).to_offset(offset);
        u16::from(now.hour()) * 60 + u16::from(now.minute())
    }
}

#[async_trait]
impl Notifier for Notify {
    async fn notify(&self, notification: NewNotification) {
        if let Err(e) = self.execute(notification).await {
            tracing::warn!(error = %e, "notification not recorded");
        }
    }
}

#[cfg(test)]
mod tests {
    use lar_domain::notifications::{Category, Level, QuietHours};

    use super::super::fakes::{World, channel};
    use super::*;

    fn event(level: Level) -> NewNotification {
        NewNotification::new(Category::Disks, level, "disk_health_worse", "sda got worse").with("disk", "sda")
    }

    #[tokio::test]
    async fn records_and_sends_to_channels_that_want_the_level() {
        let w = World::new();
        w.channels
            .add(&channel("Mail", w.email(), Level::Info))
            .await
            .unwrap();
        w.channels
            .add(&channel("Hook", w.webhook(), Level::Critical))
            .await
            .unwrap();
        w.with_smtp().await;
        let saved = w.notify().execute(event(Level::Warning)).await.unwrap();
        assert!(!saved.read);
        assert_eq!(w.store.list(10).await.unwrap().len(), 1);
        assert_eq!(w.mail.sent(), ["a@b.com: [disk_health_worse] sda"]);
        assert!(w.hooks.sent().is_empty());
    }

    #[tokio::test]
    async fn quiet_hours_hold_back_all_but_critical() {
        let w = World::new();
        w.channels
            .add(&channel("Hook", w.webhook(), Level::Info))
            .await
            .unwrap();
        // The fake clock reads 03:00 UTC with offset -3: local 00:00.
        w.settings_store
            .save(&DeliverySettings {
                smtp: None,
                quiet_hours: Some(QuietHours::new(22 * 60, 7 * 60).unwrap()),
            })
            .await
            .unwrap();
        w.notify().execute(event(Level::Warning)).await.unwrap();
        assert!(w.hooks.sent().is_empty());
        w.notify().execute(event(Level::Critical)).await.unwrap();
        assert_eq!(w.hooks.sent().len(), 1);
        assert_eq!(w.store.list(10).await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn a_failing_channel_does_not_stop_the_others_or_the_record() {
        let w = World::new();
        w.channels
            .add(&channel("Mail", w.email(), Level::Info))
            .await
            .unwrap(); // no SMTP set up
        w.channels
            .add(&channel("Hook", w.webhook(), Level::Info))
            .await
            .unwrap();
        w.notify().notify(event(Level::Info)).await;
        assert_eq!(w.hooks.sent().len(), 1);
        assert_eq!(w.store.unread().await.unwrap(), 1);
    }
}
