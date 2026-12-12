//! Real directory exchanges on an isolated volume.

use super::*;
use flate2::{Compression, write::GzEncoder};
use std::fs::File;
use tar::{Builder, Header};

const INDEX: &str = "<script src=\"/assets/app.js\"></script>";

fn fixture() -> (tempfile::TempDir, WebDirectory) {
    let root = tempfile::tempdir().unwrap();
    let live = root.path().join("web");
    fs::create_dir_all(live.join("assets")).unwrap();
    fs::write(live.join(MARKER), "1.0.0 0\n").unwrap();
    fs::write(live.join("index.html"), INDEX).unwrap();
    fs::write(live.join("sw.js"), "worker").unwrap();
    fs::write(live.join("assets/app.js"), "original").unwrap();
    (
        root,
        WebDirectory {
            live,
            version: "1.0.0".into(),
        },
    )
}

fn archive(root: &Path, marker: &str, script: &str, extra: Option<(&str, tar::EntryType)>) -> PathBuf {
    let archive = root.join("test.tar.gz");
    let mut builder = Builder::new(GzEncoder::new(
        File::create(&archive).unwrap(),
        Compression::fast(),
    ));
    for (name, body) in [
        (MARKER, marker),
        ("index.html", INDEX),
        ("sw.js", "worker"),
        ("assets/app.js", script),
    ] {
        let mut header = Header::new_gnu();
        header.set_size(body.len() as u64);
        builder
            .append_data(&mut header, format!("bundle/{name}"), body.as_bytes())
            .unwrap();
    }
    if let Some((path, kind)) = extra {
        let mut header = Header::new_gnu();
        header.set_size(0);
        header.set_entry_type(kind);
        builder.append_data(&mut header, path, std::io::empty()).unwrap();
    }
    builder.into_inner().unwrap().finish().unwrap();
    archive
}

#[tokio::test]
async fn two_exchanges_keep_the_bundled_interface_for_local_restore() {
    let (root, web) = fixture();
    for n in 1..=2 {
        let file = archive(root.path(), &format!("1.0.0 {n}"), "updated", None);
        web.publish(&file, "bundle", n).unwrap();
        assert_eq!(web.revision().await.unwrap(), n);
        assert!(web.publish(&file, "bundle", n).is_err());
    }
    web.restore().await.unwrap();
    assert_eq!(web.revision().await.unwrap(), 0);
    assert_eq!(
        fs::read_to_string(web.live.join("assets/app.js")).unwrap(),
        "original"
    );
    assert!(web.restore().await.is_err());
}

#[tokio::test]
async fn refuses_an_original_left_over_from_another_server_version() {
    let (root, web) = fixture();
    web.publish(&archive(root.path(), "1.0.0 1", "updated", None), "bundle", 1)
        .unwrap();
    fs::write(web.original().join(MARKER), "0.9.0 0").unwrap();
    assert!(web.restore().await.is_err());
    assert_eq!(web.revision().await.unwrap(), 1);
}

#[test]
fn leaves_an_unmanaged_sibling_intact() {
    let (root, web) = fixture();
    fs::create_dir(web.original()).unwrap();
    let other = web.original().join("unrelated");
    fs::write(&other, "keep").unwrap();
    assert!(
        web.publish(&archive(root.path(), "1.0.0 1", "updated", None), "bundle", 1)
            .is_err()
    );
    assert!(other.exists());
}

#[test]
fn rejected_packages_leave_the_live_directory_untouched() {
    use tar::EntryType::{Link, Regular, Symlink};
    let (root, web) = fixture();
    for (marker, script, extra) in [
        ("1.0.1 1", "code", None),
        ("1.0.0 2", "code", None),
        ("1.0.0 1", "", None),
        ("1.0.0 1", "code", Some(("other/app.js", Regular))),
        ("1.0.0 1", "code", Some(("bundle/app.js", Symlink))),
        ("1.0.0 1", "code", Some(("bundle/app.js", Link))),
        ("1.0.0 1", "code", Some(("bundle/install.sh", Regular))),
        ("1.0.0 1", "code", Some(("bundle/sw.js", Regular))),
    ] {
        let file = archive(root.path(), marker, script, extra);
        assert!(web.publish(&file, "bundle", 1).is_err());
        assert_eq!(
            fs::read_to_string(web.live.join("assets/app.js")).unwrap(),
            "original"
        );
        assert!(!web.original().exists());
    }
}

/// Exercise the release-owner packaging script through the real HTTP fetcher and filesystem.
#[tokio::test]
#[ignore = "requires scripts/build-web-ota.sh 1"]
async fn install_built_interface_and_restore() {
    use axum::{Router, routing::get};
    use lar_domain::updates::Version;
    let (_root, mut web) = fixture();
    web.version = env!("CARGO_PKG_VERSION").to_owned();
    fs::write(web.live.join(MARKER), format!("{} 0\n", web.version)).unwrap();
    let top_dir = format!("lar-{}-web.1", web.version);
    let file_name = format!("{top_dir}.tar.gz");
    let dist = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dist");
    let bytes = fs::read(dist.join(&file_name)).unwrap();
    let digest = fs::read_to_string(dist.join(format!("{file_name}.sha256"))).unwrap();
    let routes = Router::new()
        .route("/archive", get(async move || bytes))
        .route("/checksum", get(async move || digest));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, routes).await });
    let package = PackageRef {
        delta: None,
        version: Version::parse(&web.version).unwrap(),
        top_dir,
        file_name,
        archive_url: format!("{base}/archive"),
        checksum_url: format!("{base}/checksum"),
    };
    web.install(1, &package).await.unwrap();
    task.abort();
    assert_eq!(web.revision().await.unwrap(), 1);
    assert!(
        fs::read_to_string(web.live.join("index.html"))
            .unwrap()
            .contains("<title>LarOS</title>")
    );
    web.restore().await.unwrap();
    assert_eq!(web.revision().await.unwrap(), 0);
}
