use std::path::Path;
use std::sync::Arc;

use lar_domain::power::PowerMeter;

use super::{CpuLoadMeter, PmicMeter, RaplMeter};

/// Picks the best power meter this machine has: the Raspberry Pi 5 PMIC,
/// then RAPL counters, then the CPU-load estimate (always available).
pub async fn probe_power_meter(
    pmic: PmicMeter,
    powercap_root: &Path,
    proc_root: &Path,
) -> Arc<dyn PowerMeter> {
    let meter: Arc<dyn PowerMeter> = match pmic.read().await {
        Ok(_) => Arc::new(pmic),
        Err(e) => {
            tracing::debug!(error = %e, "no PMIC power reading");
            match RaplMeter::discover(powercap_root).await {
                Some(rapl) => Arc::new(rapl),
                None => Arc::new(CpuLoadMeter::new(proc_root)),
            }
        }
    };
    tracing::info!(source = meter.source().as_str(), "power meter chosen");
    meter
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use lar_domain::power::PowerSource;

    use super::*;

    #[tokio::test]
    async fn falls_back_to_rapl_then_the_estimate() {
        let root = tempfile::tempdir().unwrap();
        let no_pmic = || PmicMeter::new("lar-no-vcgencmd");
        let meter = probe_power_meter(no_pmic(), root.path(), Path::new("/proc")).await;
        assert_eq!(meter.source(), PowerSource::Estimate);

        let zone = root.path().join("intel-rapl:0");
        std::fs::create_dir_all(&zone).unwrap();
        std::fs::write(zone.join("energy_uj"), "1\n").unwrap();
        let meter = probe_power_meter(no_pmic(), root.path(), Path::new("/proc")).await;
        assert_eq!(meter.source(), PowerSource::Rapl);
    }
}
