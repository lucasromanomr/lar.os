use std::time::SystemTime;

/// Where a power figure comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerSource {
    /// Raspberry Pi 5 power management chip, read with `vcgencmd pmic_read_adc`.
    PiPmic,
    /// Intel/AMD RAPL energy counters under `/sys/class/powercap`.
    Rapl,
    /// No meter: estimated from CPU load and configured idle/max watts.
    Estimate,
}

impl PowerSource {
    /// The wire word: `piPmic`, `rapl` or `estimate`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::PiPmic => "piPmic",
            Self::Rapl => "rapl",
            Self::Estimate => "estimate",
        }
    }

    /// Whether the figure covers USB devices, disks and power supply losses.
    /// No source does today: the PMIC sees only the board rails, RAPL only the
    /// CPU package, and the estimate only models the CPU.
    pub fn includes_peripherals(self) -> bool {
        false
    }
}

/// What a meter reports.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MeterValue {
    /// A measured draw, in watts.
    Watts(f64),
    /// The share of time the CPUs were busy since the last reading, 0..=1;
    /// turned into watts with the configured estimate.
    CpuBusy(f64),
}

/// The draw at one moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PowerReading {
    pub watts: f64,
    pub source: PowerSource,
    pub at: SystemTime,
}

/// Linear estimate: `idle` watts at rest, `max` at full CPU load.
/// `busy` is clamped to 0..=1; a non-finite `busy` counts as idle.
pub fn estimate_watts(idle: f64, max: f64, busy: f64) -> f64 {
    let busy = if busy.is_finite() {
        busy.clamp(0.0, 1.0)
    } else {
        0.0
    };
    idle + (max - idle) * busy
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn estimate_is_linear_and_clamped() {
        assert!((estimate_watts(4.0, 12.0, 0.0) - 4.0).abs() < 1e-9);
        assert!((estimate_watts(4.0, 12.0, 0.5) - 8.0).abs() < 1e-9);
        assert!((estimate_watts(4.0, 12.0, 1.0) - 12.0).abs() < 1e-9);
        assert!((estimate_watts(4.0, 12.0, 1.7) - 12.0).abs() < 1e-9);
        assert!((estimate_watts(4.0, 12.0, -0.2) - 4.0).abs() < 1e-9);
        assert!((estimate_watts(4.0, 12.0, f64::NAN) - 4.0).abs() < 1e-9);
    }

    #[test]
    fn no_source_claims_peripherals() {
        for s in [PowerSource::PiPmic, PowerSource::Rapl, PowerSource::Estimate] {
            assert!(!s.includes_peripherals(), "{}", s.as_str());
        }
    }
}
