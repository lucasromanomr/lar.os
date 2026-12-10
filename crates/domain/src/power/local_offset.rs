use async_trait::async_trait;
use time::UtcOffset;

use crate::DomainError;

/// Port: the offset from UTC of the machine's own time zone, right now.
#[async_trait]
pub trait LocalOffset: Send + Sync {
    /// The current offset (it changes with daylight saving time and zone changes).
    async fn offset(&self) -> Result<UtcOffset, DomainError>;
}
