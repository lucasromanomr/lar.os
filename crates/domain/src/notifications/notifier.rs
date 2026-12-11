use async_trait::async_trait;

use super::NewNotification;

/// Port: report an event. Other features hold an `Arc<dyn Notifier>` and call
/// this; storing it and sending it out happen elsewhere and never fail the
/// caller (problems are logged by the implementation).
#[async_trait]
pub trait Notifier: Send + Sync {
    async fn notify(&self, notification: NewNotification);
}
