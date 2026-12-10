use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::desktop::{DesktopLayout, DesktopLayoutStore};

/// Use case: replaces the saved desktop layout with the one the interface sends after a drag.
#[derive(Clone)]
pub struct SaveDesktopLayout {
    store: Arc<dyn DesktopLayoutStore>,
}

impl std::fmt::Debug for SaveDesktopLayout {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SaveDesktopLayout").finish_non_exhaustive()
    }
}

impl SaveDesktopLayout {
    pub fn new(store: Arc<dyn DesktopLayoutStore>) -> Self {
        Self { store }
    }

    pub async fn execute(&self, layout: DesktopLayout) -> Result<DesktopLayout, DomainError> {
        self.store.save(&layout).await?;
        Ok(layout)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use lar_domain::desktop::{DesktopItem, DesktopItemId};

    use super::*;
    use crate::desktop::GetDesktopLayout;
    use crate::desktop::fakes::MemoryLayout;

    #[tokio::test]
    async fn saves_and_reads_back() {
        let store = Arc::new(MemoryLayout::default());
        let get = GetDesktopLayout::new(store.clone());
        assert!(get.execute().await.unwrap().items().is_empty());

        let item = DesktopItem::new(DesktopItemId::parse("app:jellyfin").unwrap(), 10, 20).unwrap();
        let layout = DesktopLayout::new(vec![item]).unwrap();
        SaveDesktopLayout::new(store)
            .execute(layout.clone())
            .await
            .unwrap();
        assert_eq!(get.execute().await.unwrap(), layout);
    }
}
