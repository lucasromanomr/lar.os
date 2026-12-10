#![allow(clippy::unwrap_used)]

use std::fs;
use std::sync::Arc;
use std::time::Duration;

use lar_application::imports::{ImportDeps, SubmitImport};
use lar_domain::files::RelativePath;
use lar_domain::imports::{ImportFilter, ImportJobStore, ImportMode, ImportRequest, JobStatus, Organize};
use lar_infrastructure::auth::SystemClock;
use lar_infrastructure::imports::{
    ChannelImportQueue, LocalImportFiles, SqliteImportJobStore, WatchProgressHub,
};

use super::*;

fn request(i: usize) -> ImportRequest {
    ImportRequest::new(
        RelativePath::parse(&format!("Volumes/Card{i}")).unwrap(),
        RelativePath::parse(&format!("Photos{i}")).unwrap(),
        ImportMode::Copy,
        ImportFilter::Media,
        Organize::ByDate,
        true,
    )
    .unwrap()
}

#[tokio::test]
async fn parallel_submissions_queue_and_all_finish() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    for i in 0..4 {
        fs::create_dir_all(root.join(format!("Volumes/Card{i}/DCIM"))).unwrap();
        fs::create_dir_all(root.join(format!("Photos{i}"))).unwrap();
        for n in 0..3 {
            fs::write(
                root.join(format!("Volumes/Card{i}/DCIM/IMG_{n}.JPG")),
                vec![n as u8; 100_000],
            )
            .unwrap();
        }
        fs::write(root.join(format!("Volumes/Card{i}/notes.txt")), "x").unwrap();
    }
    let store = Arc::new(SqliteImportJobStore::new(
        lar_infrastructure::db::memory().await.unwrap(),
    ));
    let (queue, rx) = ChannelImportQueue::new(QUEUE_CAPACITY);
    let deps = ImportDeps {
        store: store.clone(),
        files: Arc::new(LocalImportFiles::open(root).unwrap()),
        hub: Arc::new(WatchProgressHub::default()),
        queue: Arc::new(queue),
        cancels: ImportCancels::default(),
        clock: Arc::new(SystemClock),
    };
    let stop = CancellationToken::new();
    let worker = spawn(
        rx,
        RunImport::new(deps.clone()),
        deps.cancels.clone(),
        stop.clone(),
    );

    let submits: Vec<_> = (0..4)
        .map(|i| {
            let submit = SubmitImport::new(deps.clone());
            tokio::spawn(async move { submit.execute(request(i)).await.unwrap() })
        })
        .collect();
    for s in submits {
        s.await.unwrap();
    }
    let all_done = async {
        loop {
            let jobs = store.list().await.unwrap();
            if jobs.iter().all(|j| j.status.is_finished()) {
                return jobs;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    };
    let jobs = tokio::time::timeout(Duration::from_secs(10), all_done)
        .await
        .unwrap();
    assert_eq!(jobs.len(), 4);
    for job in &jobs {
        assert_eq!(job.status, JobStatus::Done, "{:?}", job.progress.errors);
        assert_eq!((job.progress.files_total, job.progress.files_done), (3, 3));
    }
    // One at a time: no job started before the previous one finished.
    let mut by_start: Vec<_> = jobs
        .iter()
        .map(|j| (j.started_at.unwrap(), j.finished_at.unwrap()))
        .collect();
    by_start.sort();
    assert!(by_start.windows(2).all(|w| w[0].1 <= w[1].0));
    for i in 0..4 {
        let month = fs::read_dir(root.join(format!("Photos{i}"))).unwrap().count();
        assert_eq!(month, 1, "one year folder");
    }

    stop.cancel();
    tokio::time::timeout(Duration::from_secs(5), worker)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn shutdown_ends_the_streams_of_queued_jobs() {
    use futures_util::StreamExt;
    use lar_domain::imports::ImportProgressHub;

    let tmp = tempfile::tempdir().unwrap();
    for i in 0..2 {
        fs::create_dir_all(tmp.path().join(format!("Volumes/Card{i}"))).unwrap();
        fs::create_dir_all(tmp.path().join(format!("Photos{i}"))).unwrap();
    }
    let hub = Arc::new(WatchProgressHub::default());
    let (queue, rx) = ChannelImportQueue::new(QUEUE_CAPACITY);
    let deps = ImportDeps {
        store: Arc::new(SqliteImportJobStore::new(
            lar_infrastructure::db::memory().await.unwrap(),
        )),
        files: Arc::new(LocalImportFiles::open(tmp.path()).unwrap()),
        hub: hub.clone(),
        queue: Arc::new(queue),
        cancels: ImportCancels::default(),
        clock: Arc::new(SystemClock),
    };
    let mut streams = Vec::new();
    for i in 0..2 {
        let job = SubmitImport::new(deps.clone()).execute(request(i)).await.unwrap();
        streams.push(hub.watch(job.id).unwrap());
    }
    // The server is already shutting down when the worker looks at its queue.
    let stop = CancellationToken::new();
    stop.cancel();
    spawn(rx, RunImport::new(deps.clone()), deps.cancels.clone(), stop)
        .await
        .unwrap();
    for stream in streams {
        let ended = tokio::time::timeout(Duration::from_secs(5), stream.collect::<Vec<_>>()).await;
        assert!(ended.is_ok(), "a queued job's stream stayed open after shutdown");
    }
}
