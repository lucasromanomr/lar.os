//! Routes under `/api/v1/notifications`: the center (list, read, delete), the
//! channels notifications go out through and the delivery settings.

mod add_channel;
mod get_delivery;
mod list;
mod list_channels;
mod mark_read;
mod remove;
mod remove_channel;
mod test_channel;
mod update_channel;
mod update_delivery;

use std::collections::BTreeMap;
use std::future::Future;
use std::time::{SystemTime, UNIX_EPOCH};

use axum::Router;
use axum::routing::{delete, get, post};
use lar_application::notifications::{
    AddChannel, GetDeliverySettings, ListChannels, ListNotifications, MarkNotificationsRead, RemoveChannel,
    RemoveNotifications, TestChannel, UpdateChannel, UpdateDeliverySettings,
};
use lar_domain::DomainError;
use lar_domain::notifications::{Channel, Notification, Target};
use serde::Serialize;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use ts_rs::TS;

pub use add_channel::NewChannelDto;
pub use get_delivery::{DeliveryDto, QuietHoursDto, SmtpDto};
pub use list::NotificationPageDto;
pub use update_channel::ChannelPatchDto;
pub use update_delivery::{DeliveryInputDto, SmtpInputDto};

/// Use cases of the notifications feature.
#[derive(Debug, Clone)]
pub struct NotificationsState {
    pub list: ListNotifications,
    pub mark_read: MarkNotificationsRead,
    pub remove: RemoveNotifications,
    pub list_channels: ListChannels,
    pub add_channel: AddChannel,
    pub update_channel: UpdateChannel,
    pub remove_channel: RemoveChannel,
    pub test_channel: TestChannel,
    pub get_delivery: GetDeliverySettings,
    pub update_delivery: UpdateDeliverySettings,
}

/// Routes under `/api/v1/notifications`.
pub fn routes(state: NotificationsState) -> Router {
    Router::new()
        .route("/", get(list::handle).delete(remove::all))
        .route("/read", post(mark_read::all))
        .route("/{id}", delete(remove::one))
        .route("/{id}/read", post(mark_read::one))
        .route("/channels", get(list_channels::handle).post(add_channel::handle))
        .route(
            "/channels/{id}",
            axum::routing::patch(update_channel::handle).delete(remove_channel::handle),
        )
        .route("/channels/{id}/test", post(test_channel::handle))
        .route(
            "/delivery",
            get(get_delivery::handle).put(update_delivery::handle),
        )
        .with_state(state)
}

/// Runs a use case in a task of its own, so a client that hangs up cannot cut a write short.
async fn detached<T: Send + 'static>(
    what: &'static str,
    work: impl Future<Output = Result<T, DomainError>> + Send + 'static,
) -> Result<T, DomainError> {
    tokio::spawn(work)
        .await
        .map_err(|e| DomainError::external(what, e))?
}

/// One notification in the center.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct NotificationDto {
    #[ts(type = "number")]
    pub id: i64,
    /// `system`, `disks`, `apps`, `security`, `updates`, `backup` or `tasks`.
    pub category: String,
    /// `info`, `warning` or `critical`.
    pub level: String,
    /// What happened; the UI words it with `notifications.event.<camelCode>.*`.
    pub code: String,
    pub params: BTreeMap<String, String>,
    /// English text for codes the catalog does not know.
    pub message: String,
    /// RFC 3339, UTC.
    pub created_at: String,
    pub read: bool,
}

impl From<Notification> for NotificationDto {
    fn from(n: Notification) -> Self {
        Self {
            id: n.id,
            category: n.event.category.as_str().to_owned(),
            level: n.event.level.as_str().to_owned(),
            code: n.event.code,
            params: n.event.params.into_iter().collect(),
            message: n.event.message,
            created_at: rfc3339(n.created_at),
            read: n.read,
        }
    }
}

/// A saved channel. Secrets (webhook URL, bot token) never come back.
#[derive(Debug, Serialize, TS)]
#[serde(rename_all = "camelCase")]
#[ts(export)]
pub struct ChannelDto {
    #[ts(type = "number")]
    pub id: i64,
    pub name: String,
    /// `email`, `webhook` or `telegram`.
    pub kind: String,
    /// The email address, the webhook's host or the Telegram chat id.
    pub summary: String,
    /// Webhook body shape: `generic`, `discord`, `slack` or `ntfy`; null for other kinds.
    pub format: Option<String>,
    pub min_level: String,
    pub enabled: bool,
}

impl From<Channel> for ChannelDto {
    fn from(c: Channel) -> Self {
        let format = match &c.target {
            Target::Webhook { format, .. } => Some(format.as_str().to_owned()),
            _ => None,
        };
        Self {
            id: c.id,
            name: c.name.to_string(),
            kind: c.target.kind().to_owned(),
            summary: c.target.summary(),
            format,
            min_level: c.min_level.as_str().to_owned(),
            enabled: c.enabled,
        }
    }
}

fn rfc3339(t: SystemTime) -> String {
    let secs = t.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    OffsetDateTime::from_unix_timestamp(i64::try_from(secs).unwrap_or(0))
        .unwrap_or(OffsetDateTime::UNIX_EPOCH)
        .format(&Rfc3339)
        .unwrap_or_default()
}
