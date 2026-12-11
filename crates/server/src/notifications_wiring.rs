//! The notifications feature's state, and the [`Notifier`] other features report through.

use std::sync::Arc;

use async_trait::async_trait;
use lar_api::notifications::NotificationsState;
use lar_application::notifications::{
    AddChannel, Delivery, GetDeliverySettings, ListChannels, ListNotifications, MarkNotificationsRead,
    Notify, RemoveChannel, RemoveNotifications, TestChannel, UpdateChannel, UpdateDeliverySettings,
};
use lar_domain::notifications::{NewNotification, Notifier};
use lar_domain::settings::SettingsStore;
use lar_infrastructure::SqlitePool;
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::notifications::{
    CatalogRenderer, HttpWebhookSender, SmtpMailSender, SqliteChannelStore, SqliteDeliverySettingsStore,
    SqliteNotificationStore,
};
use lar_infrastructure::power::DateOffset;

/// Reports in a task of its own, so a slow mail server never holds up the
/// sign-in or check that noticed the event.
// shortcut: a notification still being sent when the server stops is lost.
struct Detached(Notify);

#[async_trait]
impl Notifier for Detached {
    async fn notify(&self, notification: NewNotification) {
        let notify = self.0.clone();
        tokio::spawn(async move { notify.notify(notification).await });
    }
}

/// Builds the use cases and the notifier handed to other features.
pub fn build(
    db: SqlitePool,
    server_settings: Arc<dyn SettingsStore>,
) -> anyhow::Result<(NotificationsState, Arc<dyn Notifier>)> {
    let store = Arc::new(SqliteNotificationStore::new(db.clone()));
    let channels = Arc::new(SqliteChannelStore::new(db.clone()));
    let settings = Arc::new(SqliteDeliverySettingsStore::new(db));
    let delivery = Delivery {
        settings: settings.clone(),
        server_settings,
        renderer: Arc::new(CatalogRenderer::new()),
        mail: Arc::new(SmtpMailSender::new()),
        webhooks: Arc::new(HttpWebhookSender::new()?),
    };
    let notify = Notify::new(
        store.clone(),
        channels.clone(),
        delivery.clone(),
        Arc::new(SystemClock),
        Arc::new(DateOffset::system()),
    );
    let state = NotificationsState {
        list: ListNotifications::new(store.clone()),
        mark_read: MarkNotificationsRead::new(store.clone()),
        remove: RemoveNotifications::new(store),
        list_channels: ListChannels::new(channels.clone()),
        add_channel: AddChannel::new(channels.clone()),
        update_channel: UpdateChannel::new(channels.clone()),
        remove_channel: RemoveChannel::new(channels.clone()),
        test_channel: TestChannel::new(channels, delivery),
        get_delivery: GetDeliverySettings::new(settings.clone()),
        update_delivery: UpdateDeliverySettings::new(settings),
    };
    Ok((state, Arc::new(Detached(notify))))
}
