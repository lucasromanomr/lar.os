//! Notification adapters: SQLite stores, the SMTP and webhook senders, and the
//! wording taken from the UI's translation catalogs.

mod catalog_renderer;
mod http_webhook_sender;
mod smtp_mail_sender;
mod sqlite_channel_store;
mod sqlite_delivery_settings_store;
mod sqlite_notification_store;
mod webhook_payload;

pub use catalog_renderer::CatalogRenderer;
pub use http_webhook_sender::HttpWebhookSender;
pub use smtp_mail_sender::SmtpMailSender;
pub use sqlite_channel_store::SqliteChannelStore;
pub use sqlite_delivery_settings_store::SqliteDeliverySettingsStore;
pub use sqlite_notification_store::SqliteNotificationStore;
