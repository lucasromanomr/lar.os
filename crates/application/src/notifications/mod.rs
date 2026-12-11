//! Notification use cases: record and send events, read and tidy the center,
//! manage channels and delivery settings.

mod add_channel;
#[cfg(test)]
mod fakes;
mod get_delivery_settings;
mod list_channels;
mod list_notifications;
mod mark_notifications_read;
mod notify;
mod remove_channel;
mod remove_notifications;
mod test_channel;
mod update_channel;
mod update_delivery_settings;

pub use add_channel::AddChannel;
pub use get_delivery_settings::GetDeliverySettings;
pub use list_channels::ListChannels;
pub use list_notifications::{ListNotifications, NotificationPage};
pub use mark_notifications_read::MarkNotificationsRead;
pub use notify::{Delivery, Notify};
pub use remove_channel::RemoveChannel;
pub use remove_notifications::RemoveNotifications;
pub use test_channel::TestChannel;
pub use update_channel::UpdateChannel;
pub use update_delivery_settings::{SmtpInput, UpdateDeliverySettings};
