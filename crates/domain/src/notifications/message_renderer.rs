use super::{Message, NewNotification};
use crate::settings::Language;

/// Port: words a notification for channels outside the UI, from the same
/// catalog the UI uses. Unknown codes fall back to the English `message`.
pub trait MessageRenderer: Send + Sync {
    fn render(&self, notification: &NewNotification, language: Language) -> Message;
}
