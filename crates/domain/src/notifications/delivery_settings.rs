use super::{QuietHours, SmtpSettings};

/// How notifications leave the server: the mail server for email channels and
/// the quiet hours for all channels.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeliverySettings {
    /// `None` until someone sets up a mail server; email channels then fail.
    pub smtp: Option<SmtpSettings>,
    /// `None` means channels send at any hour.
    pub quiet_hours: Option<QuietHours>,
}
