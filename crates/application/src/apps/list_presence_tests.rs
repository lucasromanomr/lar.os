use lar_domain::apps::ContainerState::*;
use lar_domain::apps::{JobPhase, PullProgress};

use super::super::fakes::{Engine, Repo, World, app, board, container, label};
use super::*;

fn presence(jobs: &Arc<JobBoard>) -> ListPresence {
    let engine = Engine {
        containers: Some(vec![container("web", Some("lar-blog"), Running)]),
        ..Default::default()
    };
    let list = ListApps::new(
        Arc::new(Repo(vec![app("blog")])),
        Arc::new(engine),
        Arc::new(World::new(vec![])),
        jobs.clone(),
    );
    ListPresence::new(list, jobs.clone())
}

fn id(s: &str) -> AppId {
    AppId::parse(s).unwrap()
}

#[tokio::test]
async fn installed_apps_then_ghosts_of_installs() {
    let jobs = board();
    let first = jobs.start(&id("new"), JobKind::Install, label("new")).unwrap();
    let second = jobs
        .start(&id("later"), JobKind::Install, label("later"))
        .unwrap();
    second.pull_progress(0, 1, PullProgress { done: 5, total: 10 });
    let o = presence(&jobs).execute().await.unwrap();
    let rows: Vec<_> = o
        .apps
        .iter()
        .map(|a| (a.app_id.as_str(), a.presence, a.ghost, a.label.name.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            ("blog", AppPresence::Running, false, "BLOG"),
            ("new", AppPresence::Installing, true, "NEW"),
            ("later", AppPresence::Installing, true, "LATER"),
        ]
    );
    assert_eq!(o.apps[2].job.as_ref().unwrap().progress, 0.5);
    first.finish(Ok(()));
    let o = presence(&jobs).execute().await.unwrap();
    assert_eq!(o.apps.len(), 2, "a finished install is no ghost");
}

#[tokio::test]
async fn events_change_one_icon() {
    let jobs = board();
    let p = presence(&jobs);
    let install = jobs.start(&id("new"), JobKind::Install, label("new")).unwrap();
    let running = AppEvent::Job(jobs.list()[0].clone());
    let change = p.for_event(&running).await.unwrap().unwrap();
    let entry = change.entry.unwrap();
    assert!(entry.ghost && entry.presence == AppPresence::Installing);

    install.phase(JobPhase::Preparing, "Waiting for the page");
    let preparing = AppEvent::Job(jobs.list()[0].clone());
    let entry = p.for_event(&preparing).await.unwrap().unwrap().entry.unwrap();
    assert_eq!(entry.presence, AppPresence::Preparing);
    install.finish(Err(DomainError::external("docker", "no space")));
    let failed = AppEvent::Job(jobs.list()[0].clone());
    assert_eq!(jobs.list()[0].phase, JobPhase::Failed);
    let change = p.for_event(&failed).await.unwrap().unwrap();
    assert_eq!((change.app_id.as_str(), change.entry), ("new", None));

    let update = jobs.start(&id("blog"), JobKind::Update, label("blog")).unwrap();
    let change = p
        .for_event(&AppEvent::Job(jobs.list()[0].clone()))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(change.entry.unwrap().presence, AppPresence::Updating);
    update.finish(Ok(()));

    let died = AppEvent::Container {
        app_id: id("blog"),
        action: "die".into(),
    };
    let change = p.for_event(&died).await.unwrap().unwrap();
    assert_eq!(change.entry.unwrap().presence, AppPresence::Running);
    let exec = AppEvent::Container {
        app_id: id("blog"),
        action: "exec_start".into(),
    };
    assert_eq!(p.for_event(&exec).await.unwrap(), None);
}
