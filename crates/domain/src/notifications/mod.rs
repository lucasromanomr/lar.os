//! Notifications: what happened on the server (a disk got worse, sign-ins were
//! blocked, a task failed), kept for the in-app center and sent out to email,
//! webhooks and Telegram. See `docs/features/notifications.md`.
//!
//! Other features report events through the [`Notifier`] port and never touch
//! the stores or the channels themselves.

mod category;
mod channel;
mod channel_store;
mod delivery_settings;
mod delivery_settings_store;
mod email_address;
mod level;
mod mail_sender;
mod message;
mod message_renderer;
mod notification;
mod notification_store;
mod notifier;
mod quiet_hours;
mod smtp;
mod webhook_sender;
mod webhook_url;

pub use category::Category;
pub use channel::{Channel, ChannelName, ChannelPatch, NewChannel, Target, WebhookFormat};
pub use channel_store::ChannelStore;
pub use delivery_settings::DeliverySettings;
pub use delivery_settings_store::DeliverySettingsStore;
pub use email_address::EmailAddress;
pub use level::Level;
pub use mail_sender::MailSender;
pub use message::Message;
pub use message_renderer::MessageRenderer;
pub use notification::{NewNotification, Notification};
pub use notification_store::{KEEP_AT_MOST, NotificationStore};
pub use notifier::Notifier;
pub use quiet_hours::QuietHours;
pub use smtp::{SmtpSecurity, SmtpSettings};
pub use webhook_sender::WebhookSender;
pub use webhook_url::WebhookUrl;
