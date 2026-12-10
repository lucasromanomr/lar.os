use std::str::FromStr;

use crate::DomainError;

/// A running process as the process list shows it.
#[derive(Debug, Clone, PartialEq)]
pub struct ProcessInfo {
    pub pid: u32,
    pub name: String,
    pub user: String,
    /// Share of the whole machine since the previous listing, 0 to 100.
    pub cpu_percent: f32,
    /// Resident memory.
    pub memory_bytes: u64,
    pub command: String,
}

/// Order of the process list, always biggest first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ProcessSort {
    #[default]
    Cpu,
    Memory,
}

impl FromStr for ProcessSort {
    type Err = DomainError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "cpu" => Ok(Self::Cpu),
            "memory" => Ok(Self::Memory),
            _ => Err(DomainError::Invalid(format!(
                "sort must be \"cpu\" or \"memory\", got \"{s}\""
            ))),
        }
    }
}

impl ProcessSort {
    /// Sorts biggest first; ties fall back to the other measure, then to pid.
    pub fn apply(self, processes: &mut [ProcessInfo]) {
        processes.sort_unstable_by(|a, b| {
            let cpu = b.cpu_percent.total_cmp(&a.cpu_percent);
            let mem = b.memory_bytes.cmp(&a.memory_bytes);
            match self {
                Self::Cpu => cpu.then(mem),
                Self::Memory => mem.then(cpu),
            }
            .then(a.pid.cmp(&b.pid))
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p(pid: u32, cpu_percent: f32, memory_bytes: u64) -> ProcessInfo {
        ProcessInfo {
            pid,
            name: String::new(),
            user: String::new(),
            cpu_percent,
            memory_bytes,
            command: String::new(),
        }
    }

    #[test]
    fn parses_known_sorts_only() {
        assert_eq!("cpu".parse::<ProcessSort>().unwrap(), ProcessSort::Cpu);
        assert_eq!("memory".parse::<ProcessSort>().unwrap(), ProcessSort::Memory);
        assert!(matches!(
            "name".parse::<ProcessSort>(),
            Err(DomainError::Invalid(_))
        ));
    }

    #[test]
    fn sorts_biggest_first() {
        let mut list = vec![p(1, 1.0, 300), p(2, 5.0, 100), p(3, 1.0, 900)];
        ProcessSort::Cpu.apply(&mut list);
        assert_eq!(list.iter().map(|p| p.pid).collect::<Vec<_>>(), [2, 3, 1]);
        ProcessSort::Memory.apply(&mut list);
        assert_eq!(list.iter().map(|p| p.pid).collect::<Vec<_>>(), [3, 1, 2]);
    }
}
