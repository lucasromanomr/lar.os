use async_trait::async_trait;

use super::{IconImage, LinkUrl};
use crate::DomainError;

/// Port: fetches link icons from the network.
#[async_trait]
pub trait IconFetcher: Send + Sync {
    /// The icon of the site `page` opens: the one its HTML names, or `/favicon.ico`.
    /// `NotFound` when the site has none, `Unavailable` when it can't be reached.
    async fn site_icon(&self, page: &LinkUrl) -> Result<IconImage, DomainError>;
    /// The picture at `url`. `NotFound` when it is not a picture we accept.
    async fn image(&self, url: &LinkUrl) -> Result<IconImage, DomainError>;
}
