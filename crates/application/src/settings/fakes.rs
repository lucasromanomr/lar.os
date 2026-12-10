//! In-memory ports shared by the settings use-case tests.
#![allow(clippy::unwrap_used)]

use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use futures_util::StreamExt;
use lar_domain::DomainError;
use lar_domain::files::ByteStream;
use lar_domain::settings::{
    Settings, SettingsPatch, SettingsStore, SystemTimezone, Timezone, WallpaperStore,
};

#[derive(Debug, Default)]
pub struct MemorySettings {
    state: Mutex<(Settings, usize)>,
}

impl MemorySettings {
    pub fn current(&self) -> Settings {
        self.state.lock().unwrap().0.clone()
    }

    pub fn saves(&self) -> usize {
        self.state.lock().unwrap().1
    }

    pub fn save_now(&self, patch: SettingsPatch) -> Settings {
        let mut state = self.state.lock().unwrap();
        patch.apply_to(&mut state.0);
        state.1 += 1;
        state.0.clone()
    }
}

#[async_trait]
impl SettingsStore for MemorySettings {
    async fn load(&self) -> Result<Settings, DomainError> {
        Ok(self.current())
    }

    async fn save(&self, patch: &SettingsPatch) -> Result<Settings, DomainError> {
        Ok(self.save_now(patch.clone()))
    }
}

/// Keeps the image only if the whole stream arrived, like the real store.
#[derive(Debug, Default)]
pub struct MemoryWallpaper(Mutex<Option<Vec<u8>>>);

impl MemoryWallpaper {
    pub fn put(&self, bytes: &[u8]) {
        *self.0.lock().unwrap() = Some(bytes.to_vec());
    }

    pub fn stored(&self) -> Option<Vec<u8>> {
        self.0.lock().unwrap().clone()
    }
}

#[async_trait]
impl WallpaperStore for MemoryWallpaper {
    async fn save(&self, mut body: ByteStream) -> Result<(), DomainError> {
        let mut all = Vec::new();
        while let Some(chunk) = body.next().await {
            all.extend_from_slice(&chunk.map_err(|e| DomainError::external("upload", e))?);
        }
        self.put(&all);
        Ok(())
    }

    async fn open(&self) -> Result<ByteStream, DomainError> {
        let bytes = self
            .stored()
            .ok_or_else(|| DomainError::NotFound("custom wallpaper".into()))?;
        Ok(ByteStream::new(futures_util::stream::iter([Ok(
            bytes::Bytes::from(bytes),
        )])))
    }

    async fn exists(&self) -> Result<bool, DomainError> {
        Ok(self.stored().is_some())
    }
}

/// Knows the zones it is given (all of them when the list is empty) and records applies.
#[derive(Debug, Default)]
pub struct FakeTimezone {
    known: Vec<String>,
    applied: Mutex<Vec<String>>,
    fail: bool,
    slow: bool,
    running: Option<String>,
}

impl FakeTimezone {
    pub fn knowing(zones: &[&str]) -> Self {
        Self {
            known: zones.iter().map(|z| (*z).to_owned()).collect(),
            ..Self::default()
        }
    }

    /// The zone `current` reports, as if the machine ran on it.
    pub fn running(self, zone: &str) -> Self {
        Self {
            running: Some(zone.to_owned()),
            ..self
        }
    }

    pub fn failing(self) -> Self {
        Self { fail: true, ..self }
    }

    /// Applies take a moment, so racing applies would interleave.
    pub fn slow(self) -> Self {
        Self { slow: true, ..self }
    }

    pub fn applied(&self) -> Vec<String> {
        self.applied.lock().unwrap().clone()
    }
}

#[async_trait]
impl SystemTimezone for FakeTimezone {
    async fn exists(&self, zone: &Timezone) -> Result<bool, DomainError> {
        Ok(self.known.is_empty() || self.known.iter().any(|z| z == zone.as_str()))
    }

    async fn apply(&self, zone: &Timezone) -> Result<(), DomainError> {
        if self.slow {
            // Different zones take different times, so unserialized applies finish out of order.
            let ms = 1 + (zone.as_str().len() % 4) as u64 * 2;
            tokio::time::sleep(Duration::from_millis(ms)).await;
        }
        self.applied.lock().unwrap().push(zone.as_str().to_owned());
        if self.fail {
            return Err(DomainError::Unavailable("timedatectl"));
        }
        Ok(())
    }

    async fn current(&self) -> Result<Option<Timezone>, DomainError> {
        Ok(self.running.as_deref().map(|z| Timezone::parse(z).unwrap()))
    }
}
