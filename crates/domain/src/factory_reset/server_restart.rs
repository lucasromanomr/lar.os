/// Port: ends the LarOS process so its service manager starts it again.
pub trait ServerRestart: Send + Sync {
    /// Starts a graceful shutdown that ends in a restart. Returns at once.
    fn restart(&self);
}
