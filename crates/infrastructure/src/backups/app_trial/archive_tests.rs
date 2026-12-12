//! No database bytes may leave the stream unless both the metadata and the
//! stream itself respect the budget and expected format.

use super::*;

fn node(path: &str, size: u64) -> String {
    serde_json::json!({"path": path, "type": "file", "size": size}).to_string()
}

#[test]
fn limits_the_pair_before_extraction_and_rejects_missing_or_unexpected_nodes() {
    let db = node("/db", 4096);
    let wal = node("/db-wal", MAX_BYTES - 4096);
    assert_eq!(parse(&format!("{db}\n{wal}"), "/db").unwrap().len(), 2);
    let too_much = format!("{db}\n{}", node("/db-wal", MAX_BYTES));
    assert!(matches!(parse(&too_much, "/db"), Err(Capacity)));
    for bad in [
        wal,
        db.replace("file", "symlink"),
        format!("{db}\n{db}"),
        format!("{db}\n{}", node("/db-journal", 32)),
        format!("{db}\n{}", node("/other", 12)),
        node("/db", 0),
    ] {
        assert!(matches!(parse(&bad, "/db"), Err(Data)));
    }
}

#[tokio::test]
async fn truncated_or_oversized_streams_fail_without_exceeding_the_budget() {
    let file = &parse(&node("/db", 512), "/db").unwrap()[0];
    for len in [511, 512, 513] {
        let mut bytes = b"SQLite format 3\0".to_vec();
        bytes.resize(len, 0);
        let mut output = Vec::new();
        let result = transfer(&mut bytes.as_slice(), &mut output, file).await;
        assert_eq!(result.is_ok(), len == 512);
        assert!(output.len() <= 512);
    }
    let mut wrong = [0u8; 512].as_slice();
    assert_eq!(transfer(&mut wrong, &mut Vec::new(), file).await, Err(Data));
}

#[tokio::test]
#[ignore = "requires restic"]
async fn app_trial_reads_only_the_selected_database_and_wal_without_restoring_files() {
    use crate::backups::ResticEngine;
    use lar_domain::apps::AppId;
    use lar_domain::backups::{BackupEngine, BackupPassword, BackupRepo, Subject};
    use lar_domain::files::RelativePath;

    let root = tempfile::tempdir().unwrap();
    let data = root.path().join("AppData/laros--memos/data");
    let program = std::env::split_paths(&std::env::var_os("PATH").unwrap())
        .map(|dir| dir.join("restic"))
        .find(|path| path.is_file())
        .unwrap();
    let engine = ResticEngine::new(
        program,
        root.path().into(),
        root.path().join("cache"),
        root.path().join("scratch"),
    );
    let repo = BackupRepo {
        folder: RelativePath::parse("Backups").unwrap(),
        password: BackupPassword::parse("a long secret phrase").unwrap(),
    };
    let app = Subject::App(AppId::parse("laros--memos").unwrap());
    let mut db = b"SQLite format 3\0".to_vec();
    db.resize(512, 0x90);
    let mut wal = vec![0x37, 0x7f, 0x06, 0x82];
    wal.resize(32, 0x7a);
    std::fs::create_dir_all(&data).unwrap();
    std::fs::write(data.join("memos_prod.db"), &db).unwrap();
    std::fs::write(data.join("memos_prod.db-wal"), &wal).unwrap();
    std::fs::write(data.join("other"), "never copied").unwrap();
    engine.open_or_init(&repo).await.unwrap();
    engine
        .copy(&repo, &app, std::slice::from_ref(&data), &[])
        .await
        .unwrap();
    let snapshot = engine.snapshots(&repo).await.unwrap().pop().unwrap();
    let copy = MemosCopy::from_snapshot(&snapshot).unwrap();
    let source = engine.restic(&repo, engine.repo_dir(&repo).await.unwrap());
    let files = list(&source, &copy).await.unwrap();
    assert_eq!(files.len(), 2);
    for file in files {
        let mut output = Vec::new();
        dump(&source, &copy, &file, &mut output).await.unwrap();
        assert_eq!(&output, if file.target == DB { &db } else { &wal });
    }
    assert!(!root.path().join("scratch").exists());
}
