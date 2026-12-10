use std::future::Future;
use std::pin::Pin;

/// Work that runs after the request that started it has answered.
pub type Task = Pin<Box<dyn Future<Output = ()> + Send + 'static>>;

/// Port: runs tasks in the background. The task reports its own outcome
/// (for example in the app repository); the runner only drives it.
pub trait TaskRunner: Send + Sync {
    fn spawn(&self, task: Task);
}
