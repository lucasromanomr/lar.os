use std::time::Duration;

/// A snapshot of the machine: who it is, how long it has run, how busy it is.
#[derive(Debug, Clone, PartialEq)]
pub struct SystemSummary {
    pub hostname: String,
    pub uptime: Duration,
    pub load: LoadAverage,
    pub memory: Memory,
}

/// Run-queue averages over 1, 5 and 15 minutes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadAverage {
    pub one: f64,
    pub five: f64,
    pub fifteen: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Memory {
    pub total_bytes: u64,
    pub available_bytes: u64,
}

impl Memory {
    pub fn used_bytes(&self) -> u64 {
        self.total_bytes.saturating_sub(self.available_bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn used_never_underflows() {
        let m = Memory {
            total_bytes: 10,
            available_bytes: 20,
        };
        assert_eq!(m.used_bytes(), 0);
    }
}
