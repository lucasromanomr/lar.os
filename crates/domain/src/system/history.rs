//! Usage over time: one point a minute, kept for a week, read back in buckets.

use async_trait::async_trait;

use crate::DomainError;

/// How long the history keeps points: a week.
pub const KEEP_SECONDS: i64 = 7 * 24 * 60 * 60;

/// The server's usage averaged over one stretch of time (a minute when recorded, a bucket when
/// read back), plus what LarOS itself used in that stretch.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryPoint {
    /// Start of the stretch, in Unix seconds.
    pub at: i64,
    pub cpu_percent: f32,
    pub memory_percent: f32,
    /// `None` when the machine has no readable sensor.
    pub temperature_celsius: Option<f32>,
    /// Every interface together, loopback excluded.
    pub rx_bytes_per_sec: u64,
    pub tx_bytes_per_sec: u64,
    /// Share of the whole machine the LarOS process used (one full core of four = 25%).
    pub lar_cpu_percent: f32,
    /// Resident memory of the LarOS process.
    pub lar_memory_bytes: u64,
}

/// The windows the Monitor offers, each read back in buckets that give a chart of 60 to 288 points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryRange {
    Hour,
    Day,
    Week,
}

impl HistoryRange {
    /// Reads `hour`, `day` or `week`.
    pub fn parse(s: &str) -> Result<Self, DomainError> {
        match s {
            "hour" => Ok(Self::Hour),
            "day" => Ok(Self::Day),
            "week" => Ok(Self::Week),
            _ => Err(DomainError::invalid(
                "history_range_invalid",
                "range is hour, day or week",
            )),
        }
    }

    /// The window's length in seconds.
    pub fn span_seconds(self) -> i64 {
        match self {
            Self::Hour => 60 * 60,
            Self::Day => 24 * 60 * 60,
            Self::Week => KEEP_SECONDS,
        }
    }

    /// The length of one averaged bucket: a minute, five minutes, an hour.
    pub fn bucket_seconds(self) -> i64 {
        match self {
            Self::Hour => 60,
            Self::Day => 5 * 60,
            Self::Week => 60 * 60,
        }
    }

    /// The name used in the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hour => "hour",
            Self::Day => "day",
            Self::Week => "week",
        }
    }
}

/// What the LarOS process itself used since the previous reading.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SelfUsage {
    pub cpu_percent: f32,
    pub memory_bytes: u64,
}

/// Port: the LarOS process's own CPU share and memory. The CPU share compares against the
/// previous reading the adapter kept, so the first call reports 0.
#[async_trait]
pub trait SelfUsageProbe: Send + Sync {
    async fn usage(&self) -> Result<SelfUsage, DomainError>;
}

/// Port: where history points are kept.
#[async_trait]
pub trait HistoryStore: Send + Sync {
    /// Keeps one point.
    async fn add(&self, point: &HistoryPoint) -> Result<(), DomainError>;
    /// Points from `since` on, averaged per `bucket_seconds` (aligned to multiples of it), oldest first.
    async fn read(&self, since: i64, bucket_seconds: i64) -> Result<Vec<HistoryPoint>, DomainError>;
    /// Drops points older than `before`.
    async fn prune(&self, before: i64) -> Result<(), DomainError>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges_read_back_in_chart_sized_buckets() {
        for (name, points) in [("hour", 60), ("day", 288), ("week", 168)] {
            let r = HistoryRange::parse(name).unwrap();
            assert_eq!(r.as_str(), name);
            assert_eq!(r.span_seconds() / r.bucket_seconds(), points);
        }
    }

    #[test]
    fn unknown_ranges_are_a_rule() {
        let e = HistoryRange::parse("month").unwrap_err();
        assert_eq!(e.code(), Some("history_range_invalid"));
    }
}
