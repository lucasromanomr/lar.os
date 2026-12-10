/// One sample of how busy the machine is right now.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemMetrics {
    pub cpu: CpuUsage,
    pub memory: MemoryUsage,
    pub disks: Vec<DiskUsage>,
    pub network: Vec<NetworkRate>,
    /// Hottest thermal zone, if the machine exposes any.
    pub temperature_celsius: Option<f32>,
}

/// Busy share of the processor since the previous sample, 0 to 100.
#[derive(Debug, Clone, PartialEq)]
pub struct CpuUsage {
    pub total_percent: f32,
    pub per_core_percent: Vec<f32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MemoryUsage {
    pub total_bytes: u64,
    pub used_bytes: u64,
    pub swap_total_bytes: u64,
    pub swap_used_bytes: u64,
}

/// A mounted filesystem that stores real data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskUsage {
    pub mount_point: String,
    pub device: String,
    pub fs_type: String,
    pub total_bytes: u64,
    pub used_bytes: u64,
}

/// Traffic through one network interface since the previous sample.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetworkRate {
    pub interface: String,
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
}
