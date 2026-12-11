use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::system::{Journal, JournalEntries, JournalQuery};

/// Use case: read the LarOS service's log, the kernel's or the whole machine's.
#[derive(Clone)]
pub struct ReadJournal {
    journal: Arc<dyn Journal>,
}

impl std::fmt::Debug for ReadJournal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ReadJournal").finish_non_exhaustive()
    }
}

impl ReadJournal {
    pub fn new(journal: Arc<dyn Journal>) -> Self {
        Self { journal }
    }

    pub async fn execute(&self, query: JournalQuery) -> Result<JournalEntries, DomainError> {
        self.journal.read(query).await
    }
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use async_trait::async_trait;
    use futures_util::{StreamExt, stream};
    use lar_domain::system::{JournalEntry, JournalPriority, JournalSource, JournalTail};

    use super::*;

    struct FakeJournal;

    #[async_trait]
    impl Journal for FakeJournal {
        async fn read(&self, query: JournalQuery) -> Result<JournalEntries, DomainError> {
            let entry = JournalEntry {
                at: UNIX_EPOCH,
                priority: JournalPriority::Info,
                identifier: format!("{:?}", query.source),
                message: format!("{} entries", query.tail.get()),
                target: None,
                fields: vec![],
            };
            Ok(JournalEntries::new(stream::iter([Ok(entry)])))
        }
    }

    #[tokio::test]
    async fn passes_the_query_to_the_journal() {
        let read = ReadJournal::new(Arc::new(FakeJournal));
        let query = JournalQuery {
            source: JournalSource::Kernel,
            tail: JournalTail::new(7).unwrap(),
            follow: false,
        };
        let entries: Vec<_> = read.execute(query).await.unwrap().collect().await;
        let entry = entries[0].as_ref().unwrap();
        assert_eq!(
            (entry.identifier.as_str(), entry.message.as_str()),
            ("Kernel", "7 entries")
        );
    }
}
