use super::*;

const START: &str = "2026-12-11T15:00:00.123Z";

#[tokio::test]
async fn reads_the_shell_snapshot_after_the_server_restarts() {
    let dir = tempfile::tempdir().unwrap();
    let json = format!(
        r#"{{
      "startedAt":"{START}","updatedAt":"2026-12-11T15:02:00Z",
      "from":"0.1.0","to":"0.2.0-beta.1","step":"rollback","downloadPercent":100,
      "rollbackFrom":"health","outcome":"rolled_back","finishedAt":"2026-12-11T15:02:00Z"
    }}"#
    );
    fs::write(dir.path().join(STATE), json).await.unwrap();
    let restarted = FileInstallJournal::new(dir.path().into());
    let mut snapshot = restarted.read().await.unwrap().unwrap();
    let finished = snapshot.finished_at.unwrap();
    snapshot.reconcile(false, finished + std::time::Duration::from_secs(3600));
    assert_eq!(snapshot.outcome, InstallOutcome::RolledBack);
    assert_eq!(snapshot.from.unwrap().to_string(), "0.1.0");
    assert_eq!(snapshot.to.unwrap().to_string(), "0.2.0-beta.1");
    assert_eq!(snapshot.rollback_from, Some(InstallStep::Health));

    fs::write(dir.path().join(STATE), "{").await.unwrap();
    assert!(restarted.read().await.is_err());
}

#[tokio::test]
async fn records_progress_and_returns_only_the_last_200_lines_of_that_attempt() {
    let dir = tempfile::tempdir().unwrap();
    let journal = FileInstallJournal::new(dir.path().into());
    assert!(journal.read().await.unwrap().is_none());
    let start = parse_time(START).unwrap();
    let state = InstallProgress {
        started_at: start,
        updated_at: start,
        step: InstallStep::Download,
        from: None,
        to: None,
        download_percent: 35,
        rollback_from: None,
        outcome: InstallOutcome::Running,
        finished_at: None,
    };
    journal.record(&state, "Downloading release").await.unwrap();
    assert_eq!(journal.read().await.unwrap(), Some(state.clone()));
    let mut log = format!("{}\t{START}\tinfo\tAn earlier attempt\n", "2026-12-11T14:50:00Z");
    for i in 0..210 {
        log.push_str(&format!("{START}\t{START}\tinfo\tLine {i}\n"));
    }
    log.push_str(&format!("{START}\t{START}\terror\tunfinished"));
    fs::write(dir.path().join(LOG), log).await.unwrap();
    let lines = journal.lines(start).await.unwrap();
    assert_eq!(lines.len(), 200);
    assert_eq!(lines[0].text, "Line 10");
    assert_eq!(lines[199].text, "Line 209");
    assert!(lines[0].seq < lines[199].seq);
}
