use super::*;

#[tokio::test]
async fn settings_copy_the_data_folder_with_a_database_copy() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let files = data.join("files");
    std::fs::create_dir_all(files.join("Docs")).unwrap();
    std::fs::create_dir_all(data.join("cache")).unwrap();
    let pool = crate::db::open(&data.join("lar.db")).await.unwrap();
    let sources = LocalBackupSources::new(
        SourceLayout {
            data_dir: data.clone(),
            files_root: files.clone(),
            apps_dir: data.join("apps"),
            cache: data.join("cache"),
        },
        pool,
    );
    let data = data.canonicalize().unwrap();
    let s = sources.paths(&Subject::System).await.unwrap();
    assert_eq!(s.paths, vec![data.clone()]);
    assert!(data.join("backup-staging/lar.db").exists());
    assert!(s.excludes.contains(&data.join("lar.db")));
    assert!(s.excludes.contains(&data.join("files")));
    assert!(s.excludes.contains(&data.join("cache")));

    let doc = Subject::Folder(RelativePath::parse("Docs").unwrap());
    assert_eq!(
        sources.paths(&doc).await.unwrap().paths,
        vec![data.join("files/Docs")]
    );
    let missing = Subject::Folder(RelativePath::parse("Nope").unwrap());
    assert_eq!(
        sources.paths(&missing).await.unwrap_err().code(),
        Some("backup_folder_missing")
    );
}
#[test]
fn mountinfo_decodes_escaped_paths() {
    assert_eq!(
        mount_points("32 1 0:2 / /DATA/My\\040disk rw - ext4 /dev/x rw\n"),
        vec![PathBuf::from("/DATA/My disk")]
    );
}

#[tokio::test]
async fn profiles_exclude_apps_from_system_and_repositories_from_files() {
    let dir = tempfile::tempdir().unwrap();
    let data = dir.path().join("data");
    let files = dir.path().join("files");
    std::fs::create_dir_all(data.join("apps/a")).unwrap();
    std::fs::write(data.join("apps/a/docker-compose.yml"), "services: {}").unwrap();
    std::fs::write(data.join("apps/a/user-data"), "data").unwrap();
    std::fs::create_dir_all(data.join("cache")).unwrap();
    std::fs::create_dir_all(files.join("backups")).unwrap();
    let pool = crate::db::open(&data.join("lar.db")).await.unwrap();
    let sources = LocalBackupSources::new(
        SourceLayout {
            data_dir: data.clone(),
            files_root: files.clone(),
            apps_dir: data.join("apps"),
            cache: data.join("cache"),
        },
        pool,
    );
    let sys = sources
        .paths_for_backup(&Subject::System, BackupProfile::System, &[])
        .await
        .unwrap();
    assert!(sys.excludes.contains(&data.join("apps")));
    let app = sources
        .paths_for_backup(
            &Subject::AppSettings(AppId::parse("a").unwrap()),
            BackupProfile::AppSettings,
            &[],
        )
        .await
        .unwrap();
    assert_eq!(app.paths, vec![data.join("apps/a/docker-compose.yml")]);
    let root = sources
        .paths_for_backup(
            &Subject::Files,
            BackupProfile::Full,
            &[RelativePath::parse("backups").unwrap()],
        )
        .await
        .unwrap();
    assert!(root.excludes.contains(&files.join("backups")));
    assert!(root.excludes.contains(&files.join("AppData")));
    assert!(root.excludes.contains(&files.join("Volumes")));
    let system = sources
        .paths_for_backup(
            &Subject::System,
            BackupProfile::Full,
            &[RelativePath::parse("backups").unwrap()],
        )
        .await
        .unwrap();
    assert!(system.excludes.contains(&files.join("backups")));
    for kept_out in ["backups", "trash", "uploads", "thumbnails", "updates"] {
        assert!(system.excludes.contains(&data.join(kept_out)), "{kept_out}");
    }
    // Another plan's disk is unplugged: its folder is gone, and the copy goes on.
    let unplugged = sources
        .paths_for_backup(
            &Subject::Files,
            BackupProfile::Full,
            &[
                RelativePath::parse("backups").unwrap(),
                RelativePath::parse("Volumes/USB2/copies").unwrap(),
            ],
        )
        .await
        .unwrap();
    assert!(unplugged.excludes.contains(&files.join("backups")));
    assert!(unplugged.excludes.contains(&files.join("Volumes/USB2/copies")));
}

#[test]
fn moved_data_is_covered_once_and_the_shared_library_is_reported_separately() {
    let apps = Path::new("/srv/apps");
    let files = Path::new("/DATA");
    let id = AppId::parse("music").unwrap();
    let moved = PathBuf::from("/DATA/Volumes/USB/LarOS-music-abcd/data");
    let library = PathBuf::from("/DATA/Media");
    let mounts = [
        AppMount::Bind {
            source: moved.join("db"),
        },
        AppMount::Bind {
            source: library.clone(),
        },
        AppMount::Volume {
            name: "cache".into(),
            mountpoint: "/docker/cache".into(),
        },
    ];
    let source = app_sources(apps, files, &id, &mounts, Some(moved.clone())).unwrap();
    assert_eq!(
        source.paths,
        [
            apps.join("music"),
            moved.clone(),
            apps.join(".locations/music"),
            PathBuf::from("/docker/cache")
        ]
    );
    assert_eq!(source.skipped, [library]);
    let stale = [AppMount::Bind {
        source: files.join("AppData/music/db"),
    }];
    assert!(app_sources(apps, files, &id, &stale, Some(moved)).is_err());
}

#[test]
fn a_restore_cannot_cross_storage_locations_or_replace_the_server_record() {
    use lar_domain::backups::SnapshotId;
    let current = vec![
        PathBuf::from("/apps/web"),
        PathBuf::from("/DATA/Volumes/USB/LarOS-web-abcd/data"),
        PathBuf::from("/apps/.locations/web"),
    ];
    let mut snapshot = Snapshot {
        id: SnapshotId::parse("abcdef01").unwrap(),
        subject: Subject::App(AppId::parse("web").unwrap()),
        time: std::time::SystemTime::UNIX_EPOCH,
        paths: current.iter().map(|p| p.display().to_string()).collect(),
        size_bytes: None,
    };
    assert_eq!(app_targets(&snapshot, &current).unwrap(), current[..2]);
    assert!(app_targets(&snapshot, &current[..1]).is_err());
    snapshot.paths[1] = "/DATA/AppData/web".to_owned();
    assert!(app_targets(&snapshot, &current).is_err());
    snapshot.paths.pop();
    assert!(app_targets(&snapshot, &current).is_err());
}
