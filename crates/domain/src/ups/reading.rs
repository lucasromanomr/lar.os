/// One look at the UPS, as NUT reports it. Missing values stay `None`: cheap models report little.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UpsReading {
    /// The mains failed and the UPS runs on its battery.
    pub on_battery: bool,
    /// The UPS itself says the battery is nearly empty.
    pub low_battery: bool,
    pub charging: bool,
    /// Battery charge, 0–100 %.
    pub charge: Option<u8>,
    /// Estimated seconds left on battery at the current load.
    pub runtime_seconds: Option<u32>,
    /// Load, 0–100 % of what the UPS can carry.
    pub load: Option<u8>,
}

/// The UPS LarOS watches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpsDevice {
    /// NUT's name for it (`lar`, `ups`…).
    pub name: String,
    /// Maker and model, when the UPS tells.
    pub model: Option<String>,
    pub reading: UpsReading,
}
