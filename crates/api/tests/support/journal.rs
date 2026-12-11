//! A fake system journal for the system route tests.
#![allow(dead_code)] // each test binary uses only part of it

use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use futures_util::stream;
use lar_application::system::ReadJournal;
use lar_domain::DomainError;
use lar_domain::system::{Journal, JournalEntries, JournalEntry, JournalPriority, JournalQuery};

/// A journal with two entries; it records the last query it was asked.
#[derive(Default)]
pub struct FakeJournal {
    pub last: Mutex<Option<JournalQuery>>,
}

#[async_trait]
impl Journal for FakeJournal {
    async fn read(&self, query: JournalQuery) -> Result<JournalEntries, DomainError> {
        *self.last.lock().unwrap() = Some(query);
        let entry = |secs, priority, message: &str| {
            Ok(JournalEntry {
                at: UNIX_EPOCH + Duration::from_secs(secs),
                priority,
                identifier: "lar".into(),
                message: message.into(),
            })
        };
        Ok(JournalEntries::new(stream::iter([
            entry(1_765_411_200, JournalPriority::Info, "listening on 0.0.0.0:3000"),
            entry(1_765_411_260, JournalPriority::Error, "docker is not answering"),
        ])))
    }
}

/// The use case over a fresh [`FakeJournal`].
pub fn read_journal() -> ReadJournal {
    ReadJournal::new(Arc::new(FakeJournal::default()))
}
