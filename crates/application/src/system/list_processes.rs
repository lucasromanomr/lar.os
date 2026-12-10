use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::system::{ProcessInfo, ProcessProbe, ProcessSort};

/// Use case: show the busiest processes, biggest first.
#[derive(Clone)]
pub struct ListProcesses {
    probe: Arc<dyn ProcessProbe>,
}

impl std::fmt::Debug for ListProcesses {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ListProcesses").finish_non_exhaustive()
    }
}

impl ListProcesses {
    pub const DEFAULT_LIMIT: usize = 50;
    pub const MAX_LIMIT: usize = 500;

    pub fn new(probe: Arc<dyn ProcessProbe>) -> Self {
        Self { probe }
    }

    pub async fn execute(&self, sort: ProcessSort, limit: usize) -> Result<Vec<ProcessInfo>, DomainError> {
        if !(1..=Self::MAX_LIMIT).contains(&limit) {
            return Err(DomainError::Invalid(format!(
                "limit must be between 1 and {}",
                Self::MAX_LIMIT
            )));
        }
        let mut processes = self.probe.processes().await?;
        sort.apply(&mut processes);
        processes.truncate(limit);
        Ok(processes)
    }
}

#[cfg(test)]
mod tests {
    use async_trait::async_trait;

    use super::*;

    struct FakeProbe;

    #[async_trait]
    impl ProcessProbe for FakeProbe {
        async fn processes(&self) -> Result<Vec<ProcessInfo>, DomainError> {
            Ok((1..=3)
                .map(|pid| ProcessInfo {
                    pid,
                    name: format!("p{pid}"),
                    user: "root".into(),
                    cpu_percent: pid as f32,
                    memory_bytes: 10 - u64::from(pid),
                    command: String::new(),
                })
                .collect())
        }
    }

    fn list() -> ListProcesses {
        ListProcesses::new(Arc::new(FakeProbe))
    }

    #[tokio::test]
    async fn sorts_and_limits() {
        let by_cpu = list().execute(ProcessSort::Cpu, 2).await.unwrap();
        assert_eq!(by_cpu.iter().map(|p| p.pid).collect::<Vec<_>>(), [3, 2]);
        let by_mem = list().execute(ProcessSort::Memory, 500).await.unwrap();
        assert_eq!(by_mem.iter().map(|p| p.pid).collect::<Vec<_>>(), [1, 2, 3]);
    }

    #[tokio::test]
    async fn rejects_out_of_range_limits() {
        for limit in [0, 501] {
            let err = list().execute(ProcessSort::Cpu, limit).await.unwrap_err();
            assert!(matches!(err, DomainError::Invalid(_)));
        }
    }
}
