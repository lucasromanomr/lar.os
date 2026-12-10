/// Longest gap between two samples that still counts as measured time. A
/// longer gap (a suspended machine, a stalled task) is cut to this many seconds.
pub const MAX_SAMPLE_GAP_SECS: f64 = 30.0;

/// Most finished hours kept in memory while the database refuses writes;
/// past this the oldest are dropped (about four days of hours).
const MAX_UNFLUSHED_HOURS: usize = 100;

/// Energy used in one clock hour.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HourEnergy {
    /// Start of the hour, Unix seconds (a multiple of 3600).
    pub hour_start: i64,
    pub wh: f64,
}

/// Energy in Wh for a draw of `watts` held for `elapsed_secs`, with the gap
/// cut to `MAX_SAMPLE_GAP_SECS` and negative or non-finite values counted as nothing.
pub fn sample_energy_wh(watts: f64, elapsed_secs: f64) -> f64 {
    if !watts.is_finite() || !elapsed_secs.is_finite() || watts <= 0.0 || elapsed_secs <= 0.0 {
        return 0.0;
    }
    watts * elapsed_secs.min(MAX_SAMPLE_GAP_SECS) / 3600.0
}

/// The hour being measured, split in minute buckets.
#[derive(Debug, Clone)]
struct OpenHour {
    start: i64,
    minutes: [f64; 60],
}

/// Collects energy in minute buckets for the current hour and keeps finished
/// hours until they are written to the store.
#[derive(Debug, Clone, Default)]
pub struct EnergyAccumulator {
    open: Option<OpenHour>,
    finished: Vec<HourEnergy>,
}

impl EnergyAccumulator {
    /// Adds `wh` at the moment `at` (Unix seconds). A moment in another hour
    /// than the open one closes the open hour first (also when the clock went back).
    pub fn add(&mut self, at: i64, wh: f64) {
        let start = at - at.rem_euclid(3600);
        if self.open.as_ref().is_some_and(|h| h.start != start) {
            self.close_open_hour();
        }
        let hour = self.open.get_or_insert(OpenHour {
            start,
            minutes: [0.0; 60],
        });
        let minute = usize::try_from(at.rem_euclid(3600) / 60).unwrap_or(0).min(59);
        hour.minutes[minute] += wh;
    }

    /// Moves the open hour, if any, to the finished list (used on shutdown).
    pub fn close_open_hour(&mut self) {
        if let Some(hour) = self.open.take() {
            self.finished.push(HourEnergy {
                hour_start: hour.start,
                wh: hour.minutes.iter().sum(),
            });
            if self.finished.len() > MAX_UNFLUSHED_HOURS {
                let extra = self.finished.len() - MAX_UNFLUSHED_HOURS;
                self.finished.drain(..extra);
            }
        }
    }

    /// Finished hours waiting to be written, oldest first.
    pub fn finished(&self) -> &[HourEnergy] {
        &self.finished
    }

    /// Forgets the finished hours once they are safely stored.
    pub fn clear_finished(&mut self) {
        self.finished.clear();
    }

    /// Everything not yet in the store: finished hours plus the open hour so far.
    pub fn unflushed(&self) -> Vec<HourEnergy> {
        let mut all = self.finished.clone();
        if let Some(hour) = &self.open {
            all.push(HourEnergy {
                hour_start: hour.start,
                wh: hour.minutes.iter().sum(),
            });
        }
        all
    }

    /// Wh in each minute of the open hour, with its start; `None` before the first sample.
    pub fn open_minutes(&self) -> Option<(i64, &[f64; 60])> {
        self.open.as_ref().map(|h| (h.start, &h.minutes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const H: i64 = 1_765_000_800; // a multiple of 3600

    #[test]
    fn energy_is_watts_times_time_with_gaps_cut() {
        assert!((sample_energy_wh(3600.0, 10.0) - 10.0).abs() < 1e-9);
        assert!(
            (sample_energy_wh(3600.0, 300.0) - 30.0).abs() < 1e-9,
            "gap cut to 30 s"
        );
        assert_eq!(sample_energy_wh(5.0, -10.0), 0.0);
        assert_eq!(sample_energy_wh(-5.0, 10.0), 0.0);
        assert_eq!(sample_energy_wh(f64::NAN, 10.0), 0.0);
    }

    #[test]
    fn fills_minute_buckets_of_the_open_hour() {
        let mut acc = EnergyAccumulator::default();
        acc.add(H + 5, 1.0);
        acc.add(H + 65, 2.0);
        acc.add(H + 70, 0.5);
        acc.add(H + 3599, 4.0);
        let (start, minutes) = acc.open_minutes().unwrap_or_else(|| panic!("open hour"));
        assert_eq!(start, H);
        assert_eq!(minutes[0], 1.0);
        assert_eq!(minutes[1], 2.5);
        assert_eq!(minutes[59], 4.0);
        assert!(acc.finished().is_empty());
        assert_eq!(
            acc.unflushed(),
            vec![HourEnergy {
                hour_start: H,
                wh: 7.5
            }]
        );
    }

    #[test]
    fn a_new_hour_closes_the_previous_one() {
        let mut acc = EnergyAccumulator::default();
        acc.add(H + 10, 1.0);
        acc.add(H + 3600, 2.0);
        assert_eq!(
            acc.finished(),
            [HourEnergy {
                hour_start: H,
                wh: 1.0
            }]
        );
        assert_eq!(acc.unflushed().len(), 2);
        acc.clear_finished();
        assert_eq!(
            acc.unflushed(),
            vec![HourEnergy {
                hour_start: H + 3600,
                wh: 2.0
            }]
        );
    }

    #[test]
    fn clock_going_back_closes_the_open_hour_too() {
        let mut acc = EnergyAccumulator::default();
        acc.add(H + 3600, 2.0);
        acc.add(H + 10, 1.0);
        assert_eq!(
            acc.finished(),
            [HourEnergy {
                hour_start: H + 3600,
                wh: 2.0
            }]
        );
        assert_eq!(acc.open_minutes().map(|(s, _)| s), Some(H));
    }

    #[test]
    fn closing_on_shutdown_and_the_memory_cap() {
        let mut acc = EnergyAccumulator::default();
        acc.close_open_hour();
        assert!(acc.finished().is_empty(), "nothing open, nothing closed");
        for i in 0..150 {
            acc.add(H + i * 3600, 1.0);
        }
        acc.close_open_hour();
        assert_eq!(acc.finished().len(), MAX_UNFLUSHED_HOURS);
        assert_eq!(acc.finished()[0].hour_start, H + 50 * 3600, "oldest dropped");
        assert!(acc.open_minutes().is_none());
    }

    #[test]
    fn negative_times_still_land_in_the_right_hour() {
        let mut acc = EnergyAccumulator::default();
        acc.add(-1, 1.0);
        assert_eq!(acc.open_minutes().map(|(s, _)| s), Some(-3600));
    }
}
