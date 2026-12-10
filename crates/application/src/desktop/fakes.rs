//! In-memory layout store for the use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::desktop::{DesktopLayout, DesktopLayoutStore};

#[derive(Default)]
pub struct MemoryLayout(pub Mutex<DesktopLayout>);

#[async_trait]
impl DesktopLayoutStore for MemoryLayout {
    async fn load(&self) -> Result<DesktopLayout, DomainError> {
        Ok(self.0.lock().unwrap().clone())
    }

    async fn save(&self, layout: &DesktopLayout) -> Result<(), DomainError> {
        *self.0.lock().unwrap() = layout.clone();
        Ok(())
    }
}
