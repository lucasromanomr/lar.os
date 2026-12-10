use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::power::{MeterValue, PowerMeter, PowerSource};

use super::command::run;

const LIMIT: Duration = Duration::from_secs(5);

/// Raspberry Pi 5 board draw from its power management chip, through
/// `vcgencmd pmic_read_adc`. Covers the board rails only: USB devices and
/// power supply losses are not seen.
#[derive(Debug, Clone)]
pub struct PmicMeter {
    program: PathBuf,
}

impl PmicMeter {
    /// Uses another program in place of `vcgencmd`, for tests.
    pub fn new(program: impl Into<PathBuf>) -> Self {
        Self {
            program: program.into(),
        }
    }

    /// The real `vcgencmd` from `PATH`.
    pub fn system() -> Self {
        Self::new("vcgencmd")
    }
}

#[async_trait]
impl PowerMeter for PmicMeter {
    fn source(&self) -> PowerSource {
        PowerSource::PiPmic
    }

    async fn read(&self) -> Result<MeterValue, DomainError> {
        let out = run("vcgencmd", &self.program, ["pmic_read_adc"], LIMIT).await?;
        parse_pmic_watts(&out)
            .map(MeterValue::Watts)
            .ok_or_else(|| DomainError::external("vcgencmd", "no rail with both current and voltage"))
    }
}

/// Sums `V × A` over every rail that reports both a current (`NAME_A current(n)=xA`)
/// and a voltage (`NAME_V volt(n)=yV`). `None` when no rail has both.
fn parse_pmic_watts(output: &str) -> Option<f64> {
    let mut rails: BTreeMap<&str, (Option<f64>, Option<f64>)> = BTreeMap::new();
    for line in output.lines() {
        let Some((left, value)) = line.trim().split_once('=') else {
            continue;
        };
        let Some(name) = left.split_whitespace().next() else {
            continue;
        };
        if let (Some(rail), Some(amps)) = (name.strip_suffix("_A"), number(value, 'A')) {
            rails.entry(rail).or_default().0 = Some(amps);
        } else if let (Some(rail), Some(volts)) = (name.strip_suffix("_V"), number(value, 'V')) {
            rails.entry(rail).or_default().1 = Some(volts);
        }
    }
    let watts: Vec<f64> = rails
        .values()
        .filter_map(|(a, v)| Some(a.as_ref()? * v.as_ref()?))
        .collect();
    (!watts.is_empty()).then(|| watts.iter().sum())
}

/// `0.71249500A` -> 0.712495 when the unit matches; negative or odd values are rejected.
fn number(raw: &str, unit: char) -> Option<f64> {
    let n: f64 = raw.trim().strip_suffix(unit)?.parse().ok()?;
    (n.is_finite() && n >= 0.0).then_some(n)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Shaped like a Raspberry Pi 5 at light load (values made up for the test).
    const SAMPLE: &str = "\
     3V7_WL_SW_A current(0)=0.00400000A
       3V3_SYS_A current(1)=0.05000000A
       1V8_SYS_A current(2)=0.20000000A
      DDR_VDD2_A current(3)=0.02000000A
       1V1_SYS_A current(5)=0.20000000A
        0V8_SW_A current(6)=0.30000000A
      VDD_CORE_A current(7)=2.01923000A
          HDMI_A current(22)=0.01000000A
     3V7_WL_SW_V volt(8)=3.70000000V
       3V3_SYS_V volt(9)=3.30000000V
       1V8_SYS_V volt(10)=1.80000000V
      DDR_VDD2_V volt(11)=1.10000000V
       1V1_SYS_V volt(13)=1.10000000V
        0V8_SW_V volt(14)=0.80000000V
      VDD_CORE_V volt(15)=0.88000000V
          HDMI_V volt(23)=5.00000000V
         EXT5V_V volt(24)=5.10000000V
          BATT_V volt(25)=0.00000000V
";

    #[test]
    fn sums_volts_times_amps_per_rail() {
        let expected = 0.004 * 3.7
            + 0.05 * 3.3
            + 0.2 * 1.8
            + 0.02 * 1.1
            + 0.2 * 1.1
            + 0.3 * 0.8
            + 2.01923 * 0.88
            + 0.01 * 5.0;
        let watts = parse_pmic_watts(SAMPLE).unwrap();
        assert!((watts - expected).abs() < 1e-9, "{watts} vs {expected}");
    }

    #[test]
    fn rails_without_a_pair_and_junk_are_ignored() {
        assert_eq!(parse_pmic_watts(""), None);
        assert_eq!(
            parse_pmic_watts("EXT5V_V volt(24)=5.1V\nBATT_V volt(25)=0V"),
            None
        );
        assert_eq!(
            parse_pmic_watts("error=1 error_msg=\"Command not registered\""),
            None
        );
        let odd =
            "VDD_CORE_A current(7)=-1.0A\nVDD_CORE_V volt(15)=0.9V\nX_A current(1)=1.0V\nX_V volt(2)=1.0V";
        assert_eq!(
            parse_pmic_watts(odd),
            None,
            "negative current and wrong unit rejected"
        );
        let one = "  VDD_CORE_A current(7)=2.0A\r\n  VDD_CORE_V volt(15)=0.9V\r\n";
        assert!((parse_pmic_watts(one).unwrap() - 1.8).abs() < 1e-9);
    }

    #[tokio::test]
    async fn missing_vcgencmd_is_unavailable() {
        let e = PmicMeter::new("lar-no-vcgencmd").read().await.unwrap_err();
        assert!(matches!(e, DomainError::Unavailable("vcgencmd")));
    }
}
