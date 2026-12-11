//! A fake system journal for the system route tests.
#![allow(dead_code)] // each test binary uses only part of it

use std::sync::{Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};

use async_trait::async_trait;
use futures_util::stream;
use lar_application::system::{ReadJournal, RestartServer};
use lar_domain::DomainError;
use lar_domain::factory_reset::ServerRestart;
use lar_domain::system::{Journal, JournalEntries, JournalEntry, JournalPriority, JournalQuery, LogField};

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
                target: (priority == JournalPriority::Error).then(|| "lar::docker".into()),
                fields: if priority == JournalPriority::Error {
                    vec![LogField {
                        key: "retry".into(),
                        value: "true".into(),
                    }]
                } else {
                    vec![]
                },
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

/// Counts restart requests.
#[derive(Default)]
pub struct CountRestarts(pub std::sync::atomic::AtomicUsize);

impl ServerRestart for CountRestarts {
    fn restart(&self) {
        self.0.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    }
}

/// The restart use case over a [`CountRestarts`] nobody reads.
pub fn restart_server() -> RestartServer {
    RestartServer::new(Arc::new(CountRestarts::default()))
}
