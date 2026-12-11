//! Use case: one look at the UPS, from the background loop: warn when the power fails or returns,
//! and power the server off before the battery runs out.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use crate::power::RequestPowerAction;
use lar_domain::DomainError;
use lar_domain::notifications::{Category, Level, NewNotification};
use lar_domain::power::PowerAction;
use lar_domain::ups::{UpsDevice, UpsEvent, UpsWatch};

use super::UpsDeps;

/// Use case: the UPS watch.
#[derive(Clone)]
pub struct CheckUps {
    deps: UpsDeps,
    power: RequestPowerAction,
    watch: Arc<Mutex<UpsWatch>>,
    /// The "shutting down" notice went out for this power cut; retries stay quiet.
    shutdown_told: Arc<AtomicBool>,
}

impl std::fmt::Debug for CheckUps {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CheckUps").finish_non_exhaustive()
    }
}

impl CheckUps {
    pub fn new(deps: UpsDeps, power: RequestPowerAction) -> Self {
        Self {
            deps,
            power,
            watch: Arc::default(),
            shutdown_told: Arc::default(),
        }
    }

    /// Without NUT or a UPS there is nothing to watch.
    pub async fn execute(&self) -> Result<(), DomainError> {
        let device = match self.deps.monitor.read().await {
            Ok(Some(device)) => device,
            Ok(None) => return Ok(()),
            Err(e) if e.code() == Some("ups_nut_missing") => return Ok(()),
            Err(e) => return Err(e),
        };
        let settings = self.deps.settings.get().await?;
        // The lock is never held across an await: events are collected first.
        let events = {
            let mut watch = self
                .watch
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            watch.see(&device.reading, settings)
        };
        for event in events {
            self.act(event, &device).await;
        }
        Ok(())
    }

    async fn act(&self, event: UpsEvent, device: &UpsDevice) {
        let charge = device
            .reading
            .charge
            .map_or_else(|| "?".to_owned(), |c| c.to_string());
        let (level, code, message) = match event {
            UpsEvent::OnBattery => (
                Level::Warning,
                "ups_on_battery",
                "the power failed; running on the UPS battery",
            ),
            UpsEvent::BackOnline => (Level::Info, "ups_back_online", "the power is back"),
            UpsEvent::ShutDown => (
                Level::Critical,
                "ups_shutting_down",
                "UPS battery low; shutting the server down",
            ),
        };
        let retry = event == UpsEvent::ShutDown && self.shutdown_told.swap(true, Ordering::Relaxed);
        if event == UpsEvent::BackOnline {
            self.shutdown_told.store(false, Ordering::Relaxed);
        }
        if !retry {
            let n = NewNotification::new(Category::System, level, code, message).with("charge", &charge);
            self.deps.notifier.notify(n).await;
        }
        if event == UpsEvent::ShutDown && !self.power_off(&charge).await {
            self.watch
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .shutdown_failed();
        }
    }

    /// Asks for the power-off; `false` when it could not start, so the next look retries.
    async fn power_off(&self, charge: &str) -> bool {
        tracing::warn!(charge = %charge, "UPS battery low: powering off");
        match self.power.execute(PowerAction::Shutdown, true) {
            Ok(pending) => match pending.run().await {
                Ok(()) => true,
                Err(e) => {
                    tracing::error!(error = %e, "UPS shutdown failed; retrying on the next reading");
                    false
                }
            },
            Err(e) => {
                tracing::warn!(error = %e, "UPS shutdown not started; retrying on the next reading");
                false
            }
        }
    }
}

#[cfg(test)]
#[path = "check_ups_tests.rs"]
mod tests;
