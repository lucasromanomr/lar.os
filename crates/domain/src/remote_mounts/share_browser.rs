use async_trait::async_trait;

use super::{Host, ShareKind};
use crate::DomainError;

/// Port: asks a host which shares it offers, to fill in the form.
#[async_trait]
pub trait ShareBrowser: Send + Sync {
    /// SMB share names (anonymous listing) or NFS export paths of `host`.
    /// `Unavailable` when `smbclient` / `showmount` is not installed.
    async fn browse(&self, kind: ShareKind, host: &Host) -> Result<Vec<String>, DomainError>;
}
