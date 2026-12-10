//! Saving the folders pinned in the Files sidebar.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, SidebarPlaces, SidebarStore};

/// Use case: replace the sidebar with a new ordered list of folders.
#[derive(Clone)]
pub struct SetSidebar {
    store: Arc<dyn SidebarStore>,
}

impl std::fmt::Debug for SetSidebar {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetSidebar").finish_non_exhaustive()
    }
}

impl SetSidebar {
    pub fn new(store: Arc<dyn SidebarStore>) -> Self {
        Self { store }
    }

    /// Folders that were deleted stay pinned; the UI shows them as missing.
    pub async fn execute(&self, places: Vec<RelativePath>) -> Result<SidebarPlaces, DomainError> {
        let places = SidebarPlaces::new(places)?;
        self.store.save(&places).await?;
        Ok(places)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use async_trait::async_trait;

    use super::*;

    #[derive(Default)]
    struct Memory(Mutex<Option<SidebarPlaces>>);

    #[async_trait]
    impl SidebarStore for Memory {
        async fn load(&self) -> Result<Option<SidebarPlaces>, DomainError> {
            Ok(self.0.lock().unwrap().clone())
        }
        async fn save(&self, places: &SidebarPlaces) -> Result<(), DomainError> {
            *self.0.lock().unwrap() = Some(places.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn saves_valid_lists_only() {
        let memory = Arc::new(Memory::default());
        let set = SetSidebar::new(memory.clone());
        let a = RelativePath::parse("A").unwrap();
        assert!(set.execute(vec![a.clone(), a.clone()]).await.is_err());
        assert_eq!(*memory.0.lock().unwrap(), None);
        set.execute(vec![a.clone()]).await.unwrap();
        assert_eq!(memory.0.lock().unwrap().as_ref().unwrap().as_slice(), [a]);
    }
}
