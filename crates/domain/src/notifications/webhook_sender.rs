use async_trait::async_trait;

use super::{Message, NewNotification, Target};
use crate::DomainError;

/// Port: posts a notification to a webhook or a Telegram chat. Email targets
/// are refused with `Invalid` (they go through [`super::MailSender`]).
#[async_trait]
pub trait WebhookSender: Send + Sync {
    async fn send(
        &self,
        target: &Target,
        notification: &NewNotification,
        message: &Message,
    ) -> Result<(), DomainError>;
}
