//! Tests of the job board: the per-app lock, failures, progress events, pruning and logs.

use std::sync::Arc;

use lar_domain::DomainError;
use lar_domain::apps::{AppId, JobKind, JobLogEvent, JobLogLevel, JobPhase, PullProgress};

use super::JobBoard;
use super::fakes::{Events, Logs, board, label};
use super::job_board::KEEP;

fn id(s: &str) -> AppId {
    AppId::parse(s).unwrap()
}

#[test]
fn one_job_per_app_until_the_handle_goes() {
    let board = board();
    let first = board.start(&id("a"), JobKind::Install, label("a")).unwrap();
    assert!(matches!(
        board.start(&id("a"), JobKind::Remove, label("a")),
        Err(DomainError::Rule { code: "app_busy", .. })
    ));
    let other = board.start(&id("b"), JobKind::Install, label("b")).unwrap();
    first.finish(Ok(()));
    board
        .start(&id("a"), JobKind::Remove, label("a"))
        .unwrap()
        .finish(Ok(()));
    drop(other);
    let phases: Vec<_> = board
        .list()
        .iter()
        .map(|j| (j.app_id.to_string(), j.phase))
        .collect();
    assert_eq!(
        phases,
        [
            ("a".into(), JobPhase::Done),
            ("b".into(), JobPhase::Failed),
            ("a".into(), JobPhase::Done)
        ]
    );
    assert_eq!(board.latest(&id("a")).unwrap().kind, JobKind::Remove);
    assert_eq!(board.list()[0].label.name, "A");
}

#[test]
fn failures_keep_the_rule_code_and_params() {
    let board = board();
    let rule = DomainError::conflict("app_port_in_use", "port 80 is in use").with("port", 80);
    board
        .start(&id("a"), JobKind::Install, label("a"))
        .unwrap()
        .finish(Err(rule));
    drop(board.start(&id("b"), JobKind::Install, label("b")).unwrap());
    let jobs = board.list();
    let of = |app: &str| jobs.iter().find(|j| j.app_id.as_str() == app).unwrap();
    assert_eq!(of("a").error.as_deref(), Some("port 80 is in use"));
    assert_eq!(of("a").error_code, Some("app_port_in_use"));
    assert_eq!(of("a").error_params, [("port", "80".to_owned())]);
    assert_eq!(of("b").error_code, Some("app_job_interrupted"));
}

#[test]
fn progress_events_are_throttled() {
    let events = Arc::new(Events::default());
    let board = JobBoard::new(events.clone(), Arc::new(Logs::default()));
    let job = board.start(&id("a"), JobKind::Install, label("a")).unwrap();
    for done in 0..=1000 {
        job.pull_progress(0, 2, PullProgress { done, total: 1000 });
    }
    let sent = events.sent.lock().unwrap().len();
    assert!((45..=52).contains(&sent), "{sent} events");
    assert!((board.list()[0].progress - 0.5).abs() < 0.011);
}

#[test]
fn finished_jobs_are_pruned_running_ones_kept() {
    let board = board();
    let running = board.start(&id("keep"), JobKind::Install, label("keep")).unwrap();
    for n in 0..60 {
        let app = format!("a{n}");
        board
            .start(&id(&app), JobKind::Install, label(&app))
            .unwrap()
            .finish(Ok(()));
    }
    let list = board.list();
    assert_eq!(list.len(), KEEP);
    assert!(list.iter().any(|j| j.id == running.id()));
}

#[test]
fn the_log_follows_phases_lines_and_the_outcome() {
    let logs = Arc::new(Logs::default());
    let board = JobBoard::new(Arc::new(Events::default()), logs.clone());
    let job = board.start(&id("a"), JobKind::Install, label("a")).unwrap();
    let job_id = job.id();
    job.phase(JobPhase::Pulling, "downloading nginx:1");
    job.phase(JobPhase::Pulling, "downloading nginx:1");
    job.log(JobLogLevel::Warn, "slow registry");
    job.finish(Err(DomainError::external("docker", "manifest unknown")));
    let (finished, lines) = board.log_since(job_id, 0).unwrap();
    assert_eq!(finished.phase, JobPhase::Failed);
    let texts: Vec<_> = lines.iter().map(|l| (l.level, l.text.as_str())).collect();
    assert_eq!(
        texts,
        [
            (JobLogLevel::Info, "Install of A started"),
            (JobLogLevel::Info, "downloading nginx:1"),
            (JobLogLevel::Warn, "slow registry"),
            (JobLogLevel::Error, "Failed: docker failed: manifest unknown"),
        ]
    );
    assert_eq!(board.log_since(job_id, 3).unwrap().1.len(), 1);
    let sent = logs.sent.lock().unwrap();
    assert_eq!(sent.last(), Some(&JobLogEvent::Ended { job: job_id }));
    assert_eq!(
        sent.iter()
            .filter(|e| matches!(e, JobLogEvent::Ended { .. }))
            .count(),
        1
    );
}

#[test]
fn an_interrupted_job_says_so_in_its_log() {
    let board = board();
    let job = board.start(&id("a"), JobKind::Update, label("a")).unwrap();
    let job_id = job.id();
    drop(job);
    let (_, lines) = board.log_since(job_id, 0).unwrap();
    assert_eq!(lines.last().unwrap().text, "The job was interrupted");
    assert!(board.log_since(lar_domain::apps::JobId(999), 0).is_none());
}
