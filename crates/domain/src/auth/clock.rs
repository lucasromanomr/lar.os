use std::time::SystemTime;

/// Port: the current time, so rules about expiry can be tested.
pub trait Clock: Send + Sync {
    fn now(&self) -> SystemTime;
}
