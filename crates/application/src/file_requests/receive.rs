//! Stream one file under a bounded transfer reservation.

use lar_domain::{
    DomainError,
    file_requests::incoming_name,
    files::ByteStream,
    notifications::{Category, Level, NewNotification},
    share_links::ShareToken,
};

use super::FileRequests;

impl FileRequests {
    /// Deliver without revealing a path or anything already in the inbox.
    pub async fn receive(
        &self,
        token: &ShareToken,
        name: &str,
        size: i64,
        body: ByteStream,
    ) -> Result<(), DomainError> {
        let inbox = self.active(token).await?;
        let name = incoming_name(name)?;
        let slot = self.transfers.reserve(&inbox, size)?;
        self.store.deliver(&inbox, name, size, body).await?;
        drop(slot);
        let notice = NewNotification::new(
            Category::Tasks,
            Level::Info,
            "file_request_received",
            format!("New file in {}", inbox.folder),
        )
        .with("folder", inbox.folder.to_string());
        self.notifier.notify(notice).await;
        Ok(())
    }
}
