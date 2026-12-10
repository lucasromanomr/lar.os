use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::files::{RelativePath, TagStore, Tags};

/// Use case: replace the tags of one item (the root has none).
#[derive(Clone)]
pub struct SetTags {
    tags: Arc<dyn TagStore>,
}

impl std::fmt::Debug for SetTags {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SetTags").finish_non_exhaustive()
    }
}

impl SetTags {
    pub fn new(tags: Arc<dyn TagStore>) -> Self {
        Self { tags }
    }

    pub async fn execute(&self, path: &RelativePath, tags: &Tags) -> Result<(), DomainError> {
        if path.is_root() {
            return Err(DomainError::Invalid("the root cannot be tagged".into()));
        }
        self.tags.set(path, tags).await
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;
    use lar_domain::files::{SearchResult, TagColor};

    use super::*;

    struct Nothing;

    #[async_trait]
    impl TagStore for Nothing {
        async fn tags_in(&self, _: &RelativePath) -> Result<Vec<(String, Tags)>, DomainError> {
            Ok(vec![])
        }
        async fn set(&self, _: &RelativePath, _: &Tags) -> Result<(), DomainError> {
            Ok(())
        }
        async fn tagged(&self, _: &RelativePath, _: TagColor) -> Result<SearchResult, DomainError> {
            Ok(SearchResult::default())
        }
    }

    #[tokio::test]
    async fn refuses_the_root() {
        let set = SetTags::new(Arc::new(Nothing));
        let red = Tags::new([TagColor::Red]);
        assert!(
            set.execute(&RelativePath::parse("").unwrap(), &red)
                .await
                .is_err()
        );
        assert!(
            set.execute(&RelativePath::parse("a").unwrap(), &red)
                .await
                .is_ok()
        );
    }
}
