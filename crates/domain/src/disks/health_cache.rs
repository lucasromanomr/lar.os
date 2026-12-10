use super::HealthSnapshot;

/// Port: holds the latest health snapshot, written by the background monitor
/// and read by every listing. Both calls are quick and never wait on I/O.
// shortcut: a port only because the application layer cannot name a tokio channel.
pub trait HealthCache: Send + Sync {
    fn latest(&self) -> HealthSnapshot;
    fn publish(&self, snapshot: HealthSnapshot);
}
