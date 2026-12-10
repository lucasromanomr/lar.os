use std::fmt;

use crate::DomainError;

/// An ISO 4217 currency code shape: three uppercase ASCII letters, such as `BRL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrencyCode(String);

impl CurrencyCode {
    /// Checks the shape only; whether the code is a real currency is the UI's concern.
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        if raw.len() == 3 && raw.bytes().all(|b| b.is_ascii_uppercase()) {
            Ok(Self(raw.to_owned()))
        } else {
            Err(DomainError::Invalid(format!(
                "{raw:?} is not a currency code (three uppercase letters, such as BRL)"
            )))
        }
    }

    /// The code as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Default for CurrencyCode {
    fn default() -> Self {
        Self("BRL".to_owned())
    }
}

impl fmt::Display for CurrencyCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// How energy is priced and how the CPU-load estimate turns into watts.
#[derive(Debug, Clone, PartialEq)]
pub struct EnergySettings {
    tariff_per_kwh: f64,
    currency: CurrencyCode,
    estimate_idle_watts: f64,
    estimate_max_watts: f64,
}

impl EnergySettings {
    /// Highest tariff accepted, per kWh in the chosen currency.
    pub const MAX_TARIFF: f64 = 100.0;
    /// Highest wattage accepted for the estimate.
    pub const MAX_WATTS: f64 = 2000.0;

    /// Checks every value: tariff in 0..=100, watts in 0..=2000, idle not above max.
    pub fn new(
        tariff_per_kwh: f64,
        currency: CurrencyCode,
        estimate_idle_watts: f64,
        estimate_max_watts: f64,
    ) -> Result<Self, DomainError> {
        if !(tariff_per_kwh.is_finite() && (0.0..=Self::MAX_TARIFF).contains(&tariff_per_kwh)) {
            return Err(DomainError::Invalid(format!(
                "the tariff must be between 0 and {} per kWh",
                Self::MAX_TARIFF
            )));
        }
        let watts_ok = |w: f64| w.is_finite() && (0.0..=Self::MAX_WATTS).contains(&w);
        if !watts_ok(estimate_idle_watts) || !watts_ok(estimate_max_watts) {
            return Err(DomainError::Invalid(format!(
                "estimate watts must be between 0 and {}",
                Self::MAX_WATTS
            )));
        }
        if estimate_idle_watts > estimate_max_watts {
            return Err(DomainError::Invalid(
                "idle watts cannot be above max watts".into(),
            ));
        }
        Ok(Self {
            tariff_per_kwh,
            currency,
            estimate_idle_watts,
            estimate_max_watts,
        })
    }

    /// Price of one kWh.
    pub fn tariff_per_kwh(&self) -> f64 {
        self.tariff_per_kwh
    }

    /// Currency of the tariff and of every cost.
    pub fn currency(&self) -> &CurrencyCode {
        &self.currency
    }

    /// Watts the estimate assumes with idle CPUs.
    pub fn estimate_idle_watts(&self) -> f64 {
        self.estimate_idle_watts
    }

    /// Watts the estimate assumes with every CPU busy.
    pub fn estimate_max_watts(&self) -> f64 {
        self.estimate_max_watts
    }

    /// Cost of `kwh` at the current tariff, rounded to cents.
    pub fn cost_of(&self, kwh: f64) -> f64 {
        (kwh * self.tariff_per_kwh * 100.0).round() / 100.0
    }
}

impl Default for EnergySettings {
    /// R$ 0.80 per kWh; estimate tuned for a Raspberry Pi 5 (4 W idle, 12 W busy).
    fn default() -> Self {
        Self {
            tariff_per_kwh: 0.80,
            currency: CurrencyCode::default(),
            estimate_idle_watts: 4.0,
            estimate_max_watts: 12.0,
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn brl() -> CurrencyCode {
        CurrencyCode::parse("BRL").unwrap()
    }

    #[test]
    fn currency_codes_are_three_uppercase_letters() {
        assert!(CurrencyCode::parse("USD").is_ok());
        for bad in ["usd", "US", "USDT", "U$D", "", "ÉUR"] {
            assert!(CurrencyCode::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(CurrencyCode::default().as_str(), "BRL");
    }

    #[test]
    fn validates_ranges() {
        assert!(EnergySettings::new(0.0, brl(), 0.0, 0.0).is_ok());
        assert!(EnergySettings::new(100.0, brl(), 2000.0, 2000.0).is_ok());
        assert!(EnergySettings::new(-0.01, brl(), 4.0, 12.0).is_err());
        assert!(EnergySettings::new(100.01, brl(), 4.0, 12.0).is_err());
        assert!(EnergySettings::new(f64::NAN, brl(), 4.0, 12.0).is_err());
        assert!(EnergySettings::new(f64::INFINITY, brl(), 4.0, 12.0).is_err());
        assert!(EnergySettings::new(0.8, brl(), -1.0, 12.0).is_err());
        assert!(EnergySettings::new(0.8, brl(), 4.0, 2000.5).is_err());
        assert!(EnergySettings::new(0.8, brl(), 13.0, 12.0).is_err());
    }

    #[test]
    fn cost_is_rounded_to_cents() {
        let s = EnergySettings::default();
        assert!((s.cost_of(1.0) - 0.80).abs() < 1e-9);
        // 4.2 kWh at 0.80 = 3.36
        assert!((s.cost_of(4.2) - 3.36).abs() < 1e-9);
        // 0.0062 kWh at 0.80 = 0.00496 -> 0.00
        assert!(s.cost_of(0.0062).abs() < 1e-9);
        let s = EnergySettings::new(0.7563, brl(), 4.0, 12.0).unwrap();
        // 10 kWh * 0.7563 = 7.563 -> 7.56
        assert!((s.cost_of(10.0) - 7.56).abs() < 1e-9);
    }
}
