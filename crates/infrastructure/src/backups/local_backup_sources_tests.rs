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
}
