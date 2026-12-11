use std::net::IpAddr;

use async_trait::async_trait;

use crate::DomainError;

use super::{DdnsConfig, DdnsStatus};

/// Port: the address the internet sees this home as (IPv4).
#[async_trait]
pub trait PublicIp: Send + Sync {
    async fn current(&self) -> Result<IpAddr, DomainError>;
}

/// Port: tells the provider the new address.
#[async_trait]
pub trait DdnsUpdater: Send + Sync {
    async fn update(&self, config: &DdnsConfig, ip: IpAddr) -> Result<(), DomainError>;
}

/// Port: the single DDNS setting and its status.
#[async_trait]
pub trait DdnsStore: Send + Sync {
    async fn get(&self) -> Result<Option<(DdnsConfig, DdnsStatus)>, DomainError>;
    /// Saves the setting; a new provider or name starts with an empty status.
    async fn save(&self, config: &DdnsConfig) -> Result<(), DomainError>;
    async fn clear(&self) -> Result<(), DomainError>;
    async fn record(&self, status: &DdnsStatus) -> Result<(), DomainError>;
}
