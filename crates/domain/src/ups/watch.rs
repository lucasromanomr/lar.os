use super::{UpsReading, UpsSettings};

/// Something worth telling or doing after a look at the UPS.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpsEvent {
    /// The mains failed.
    OnBattery,
    /// The mains came back.
    BackOnline,
    /// The battery reached the limit: power off now.
    ShutDown,
}

/// Turns successive readings into events, each once per power cut.
///
/// A charge at or under the limit has to show in two readings in a row before the
/// server powers off: some UPS drivers report an odd charge for one reading (a self
/// test, a USB hiccup). The UPS's own low-battery signal acts at once.
#[derive(Debug, Default)]
pub struct UpsWatch {
    on_battery: bool,
    shutting_down: bool,
    /// The previous reading was on battery at or under the limit.
    was_empty: bool,
}

impl UpsWatch {
    /// Events for this reading, in the order they should happen.
    pub fn see(&mut self, reading: &UpsReading, settings: UpsSettings) -> Vec<UpsEvent> {
        let mut events = Vec::new();
        if reading.on_battery && !self.on_battery {
            events.push(UpsEvent::OnBattery);
        }
        if !reading.on_battery && self.on_battery {
            events.push(UpsEvent::BackOnline);
            self.shutting_down = false;
        }
        self.on_battery = reading.on_battery;
        let at_limit = reading.on_battery && reading.charge.is_some_and(|c| c <= settings.shutdown_at);
        let empty = (reading.on_battery && reading.low_battery) || (at_limit && self.was_empty);
        self.was_empty = at_limit;
        if empty && settings.shutdown && !self.shutting_down {
            self.shutting_down = true;
            events.push(UpsEvent::ShutDown);
        }
        events
    }

    /// The power-off could not start (another power action held it, or `systemctl`
    /// failed): the next reading that is still empty asks again.
    pub fn shutdown_failed(&mut self) {
        self.shutting_down = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(on_battery: bool, charge: u8) -> UpsReading {
        UpsReading {
            on_battery,
            charge: Some(charge),
            ..UpsReading::default()
        }
    }

    #[test]
    fn one_cut_tells_once_and_shuts_down_once() {
        let mut w = UpsWatch::default();
        let s = UpsSettings::default();
        assert_eq!(w.see(&at(false, 100), s), []);
        assert_eq!(w.see(&at(true, 90), s), [UpsEvent::OnBattery]);
        assert_eq!(w.see(&at(true, 60), s), []);
        assert_eq!(w.see(&at(true, 30), s), []);
        assert_eq!(w.see(&at(true, 29), s), [UpsEvent::ShutDown]);
        assert_eq!(w.see(&at(true, 20), s), []);
        assert_eq!(w.see(&at(false, 25), s), [UpsEvent::BackOnline]);
    }

    #[test]
    fn low_battery_signal_counts_and_off_means_no_shutdown() {
        let mut w = UpsWatch::default();
        let low = UpsReading {
            on_battery: true,
            low_battery: true,
            ..UpsReading::default()
        };
        assert_eq!(
            w.see(&low, UpsSettings::default()),
            [UpsEvent::OnBattery, UpsEvent::ShutDown]
        );
        let mut w = UpsWatch::default();
        assert_eq!(
            w.see(
                &low,
                UpsSettings {
                    shutdown: false,
                    shutdown_at: 30
                }
            ),
            [UpsEvent::OnBattery]
        );
    }

    #[test]
    fn one_odd_reading_does_not_power_off_and_a_failed_one_is_retried() {
        let mut w = UpsWatch::default();
        let s = UpsSettings::default();
        assert_eq!(w.see(&at(true, 5), s), [UpsEvent::OnBattery]);
        assert_eq!(w.see(&at(true, 90), s), []);
        assert_eq!(w.see(&at(true, 5), s), []);
        assert_eq!(w.see(&at(true, 5), s), [UpsEvent::ShutDown]);
        w.shutdown_failed();
        assert_eq!(w.see(&at(true, 5), s), [UpsEvent::ShutDown]);
    }
}
