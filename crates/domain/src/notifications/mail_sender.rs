use async_trait::async_trait;

use super::{EmailAddress, Message, SmtpSettings};
use crate::DomainError;

/// Port: sends one email through an SMTP server.
#[async_trait]
pub trait MailSender: Send + Sync {
    /// `External` with the server's answer when it refuses or cannot be reached.
    async fn send(
        &self,
        smtp: &SmtpSettings,
        to: &EmailAddress,
        message: &Message,
    ) -> Result<(), DomainError>;
}
