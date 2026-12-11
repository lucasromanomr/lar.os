//! In-memory ports for the UPS use case tests.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::notifications::{NewNotification, Notifier};
use lar_domain::ups::{UpsDevice, UpsMonitor, UpsReading, UpsSettings, UpsSettingsStore, UpsSetup};

use super::UpsDeps;

#[derive(Default)]
struct State {
    nut: bool,
    device: Option<UpsDevice>,
    settings: Option<UpsSettings>,
    notices: Vec<String>,
}

/// One fake for every port. Starts without NUT.
#[derive(Clone, Default)]
pub struct World(Arc<Mutex<State>>);

impl World {
    pub fn deps(&self) -> UpsDeps {
        UpsDeps {
            monitor: Arc::new(self.clone()),
            setup: Arc::new(self.clone()),
            settings: Arc::new(self.clone()),
            notifier: Arc::new(self.clone()),
        }
    }

    pub fn reading(&self, on_battery: bool, charge: u8) {
        let mut s = self.0.lock().unwrap();
        s.nut = true;
        let reading = UpsReading {
            on_battery,
            charge: Some(charge),
            ..UpsReading::default()
        };
        s.device = Some(UpsDevice {
            name: "lar".into(),
            model: Some("APC Back-UPS".into()),
            reading,
        });
    }

    pub fn notices(&self) -> Vec<String> {
        self.0.lock().unwrap().notices.clone()
    }
}

#[async_trait]
impl UpsMonitor for World {
    async fn read(&self) -> Result<Option<UpsDevice>, DomainError> {
        let s = self.0.lock().unwrap();
        if !s.nut {
            return Err(DomainError::unavailable_rule(
                "ups_nut_missing",
                "NUT is not installed",
            ));
        }
        Ok(s.device.clone())
    }
}

#[async_trait]
impl UpsSetup for World {
    async fn configure(&self) -> Result<String, DomainError> {
        self.reading(false, 100);
        Ok("lar".into())
    }
}

#[async_trait]
impl UpsSettingsStore for World {
    async fn get(&self) -> Result<UpsSettings, DomainError> {
        Ok(self.0.lock().unwrap().settings.unwrap_or_default())
    }
    async fn save(&self, settings: UpsSettings) -> Result<(), DomainError> {
        self.0.lock().unwrap().settings = Some(settings);
        Ok(())
    }
}

#[async_trait]
impl Notifier for World {
    async fn notify(&self, n: NewNotification) {
        self.0.lock().unwrap().notices.push(n.code);
    }
}
