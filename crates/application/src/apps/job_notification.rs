//! One terminal event per app operation, independent of connected browsers.

use lar_domain::apps::{Job, JobKind};
use lar_domain::notifications::{Category, Level, NewNotification};

pub(super) fn completed(job: &Job, success: bool) -> NewNotification {
    let app = if job.label.name.trim().is_empty() {
        job.app_id.to_string()
    } else {
        job.label.name.clone()
    };
    let (level, code, result) = match (success, job.kind) {
        (false, _) => (Level::Warning, "app_job_failed", "operation failed"),
        (_, JobKind::Install) => (Level::Info, "app_job_installed", "installed"),
        (_, JobKind::Update) => (Level::Info, "app_job_updated", "updated"),
        (_, JobKind::Rollback) => (Level::Info, "app_job_rolled_back", "rolled back"),
        (_, JobKind::Remove) => (Level::Info, "app_job_removed", "removed"),
        (_, JobKind::Reconfigure) => (Level::Info, "app_job_reconfigured", "settings applied"),
    };
    NewNotification::new(Category::Apps, level, code, format!("{app}: {result}"))
        .with("app", app)
        .with("app_id", &job.app_id)
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use lar_domain::DomainError;
    use lar_domain::apps::{AppId, JobKind, JobPhase};
    use lar_domain::notifications::{Category, Level, NewNotification, Notifier};

    use crate::apps::fakes::label;
    use crate::apps::fakes_world::World;

    #[derive(Default)]
    struct Inbox(Mutex<Vec<NewNotification>>);

    #[async_trait::async_trait]
    impl Notifier for Inbox {
        async fn notify(&self, event: NewNotification) {
            self.0.lock().unwrap().push(event);
        }
    }

    #[tokio::test]
    async fn background_jobs_notify_once_without_progress_or_error_details() {
        let world = World::new(vec![]);
        let mut rt = world.runtime();
        let inbox = Arc::new(Inbox::default());
        rt.notifier = Some(inbox.clone());
        let app = AppId::parse("photos").unwrap();
        for (kind, code) in [
            (JobKind::Install, "app_job_installed"),
            (JobKind::Update, "app_job_updated"),
            (JobKind::Rollback, "app_job_rolled_back"),
            (JobKind::Remove, "app_job_removed"),
            (JobKind::Reconfigure, "app_job_reconfigured"),
            (JobKind::Install, "app_job_failed"),
        ] {
            let job = rt.board.start(&app, kind, label("photos")).unwrap();
            let fail = code == "app_job_failed";
            rt.run(job, move |_, job| async move {
                job.phase(JobPhase::Pulling, "private registry");
                if fail {
                    return Err(DomainError::Unavailable("secret"));
                }
                Ok(())
            });
            world.settle().await;
            let mut entries = inbox.0.lock().unwrap();
            assert_eq!(entries.len(), 1);
            let event = entries.pop().unwrap();
            assert_eq!(event.category, Category::Apps);
            assert_eq!(event.level, if fail { Level::Warning } else { Level::Info });
            assert_eq!(event.code, code);
            assert_eq!(
                event.params,
                [
                    ("app".into(), "PHOTOS".into()),
                    ("app_id".into(), "photos".into())
                ]
            );
            assert!(!event.message.contains("secret") && !event.message.contains("private"));
        }
    }
}
