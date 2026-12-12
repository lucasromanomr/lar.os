//! Real file paths and effective app mounts, shared across multiple installed apps.
use super::*;
use crate::apps::{LocalAppFiles, SqliteAppRepository};
use lar_domain::apps::{AppId, AppSource, InstalledApp};
use std::os::unix::fs::symlink;

#[tokio::test]
async fn libraries_require_an_existing_directory_without_links() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let files = LocalAppFiles::new(&root.join("apps"), root).unwrap();
    std::fs::create_dir_all(root.join("Media/Music")).unwrap();
    std::fs::write(root.join("Media/file"), "song").unwrap();
    symlink("Media", root.join("Alias")).unwrap();
    symlink("/etc", root.join("Outside")).unwrap();
    files
        .verify_library(&RelativePath::parse("Media/Music").unwrap())
        .await
        .unwrap();
    for folder in ["", "Media/file", "Media/Missing", "Alias/Music", "Outside"] {
        assert!(
            files
                .verify_library(&RelativePath::parse(folder).unwrap())
                .await
                .is_err()
        );
    }
}

#[tokio::test]
async fn protects_mounts_and_ancestors_until_the_last_app_disconnects() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let repo = Arc::new(SqliteAppRepository::new(crate::db::memory().await.unwrap()));
    let files = Arc::new(LocalAppFiles::new(&root.join("apps"), root).unwrap());
    let view = LocalFolderBindings::open(root, root, repo.clone(), files.clone()).unwrap();
    let media = root.join("Media");
    let library = media.join("Music");
    std::fs::create_dir_all(&library).unwrap();
    symlink("Media", root.join("Alias")).unwrap();
    let path = |s: &str| RelativePath::parse(s).unwrap();
    let id = |s: &str| AppId::parse(s).unwrap();
    for name in ["audio", "player"] {
        repo.save(&InstalledApp {
            id: id(name),
            name: name.to_owned(),
            icon: None,
            web_port: None,
            web_path: "/".into(),
            web_scheme: Default::default(),
            source: AppSource::Custom,
            version: None,
            installed_at: std::time::SystemTime::now(),
            notes: Default::default(),
        })
        .await
        .unwrap();
        let yaml = format!(
            "services:\n  music:\n    image: demo\n    volumes: ['{}:/library:ro']",
            library.display()
        );
        files.write_compose(&id(name), &yaml).await.unwrap();
    }
    for name in ["Media", "Media/Music", "Alias/Music"] {
        let blocked = view.require_unbound(&path(name)).await.unwrap_err();
        assert_eq!(blocked.code(), Some("folder_in_use_by_app"));
    }
    for name in ["Med", "Media/Music Live", "Media/Music/song"] {
        view.require_unbound(&path(name)).await.unwrap();
    }
    let shared = LocalFolderBindings::open(&media, root, repo.clone(), files.clone()).unwrap();
    assert_eq!(
        shared.mounted_by(&path("Music")).await.unwrap(),
        ["audio", "player"]
    );
    repo.delete(&id("audio")).await.unwrap();
    assert_eq!(view.mounted_by(&path("Media")).await.unwrap(), ["player"]);
    files
        .write_compose(&id("player"), "services:\n  music:\n    image: demo")
        .await
        .unwrap();
    view.require_unbound(&path("Media")).await.unwrap();
    assert!(library.is_dir());
}
