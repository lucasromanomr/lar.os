//! The storage adapter against fake `qemu-img`/`xz` scripts, a temporary
//! files root and a one-shot local HTTP server.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use lar_domain::files::RelativePath;
use lar_domain::vms::{VmName, VmStorage};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::LocalVmStorage;

fn script(path: &Path, body: &str) {
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct Fake {
    dir: tempfile::TempDir,
    storage: LocalVmStorage,
}

impl Fake {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let d = dir.path();
        std::fs::create_dir_all(d.join("files/isos")).unwrap();
        std::fs::write(d.join("files/isos/debian.ISO"), "iso").unwrap();
        std::fs::write(d.join("files/notes.txt"), "x").unwrap();
        std::fs::write(d.join("outside.iso"), "x").unwrap();
        std::os::unix::fs::symlink(d.join("outside.iso"), d.join("files/link.iso")).unwrap();
        let log = d.join("args");
        script(
            &d.join("qemu-img"),
            &format!(
                r#"echo "$@" >> "{}"
case "$1" in
  create) touch "$4" ;;
  info) echo '{{"virtual-size": 1073741824}}' ;;
esac"#,
                log.display()
            ),
        );
        script(&d.join("xz"), "exit 0");
        let storage = LocalVmStorage::open(d.join("vms"), &d.join("files"))
            .unwrap()
            .with_tools(d.join("qemu-img"), d.join("xz"), "http://127.0.0.1:9/none".into());
        Self { dir, storage }
    }

    fn args(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("args")).unwrap_or_default()
    }
}

fn name() -> VmName {
    VmName::parse("debian").unwrap()
}

#[tokio::test]
async fn finds_isos_only_inside_the_files_root() {
    let fake = Fake::new();
    let iso = fake
        .storage
        .iso(&RelativePath::parse("isos/debian.ISO").unwrap())
        .await
        .unwrap();
    assert!(iso.ends_with("files/isos/debian.ISO"));
    let not_iso = fake.storage.iso(&RelativePath::parse("notes.txt").unwrap()).await;
    assert_eq!(not_iso.unwrap_err().code(), Some("vm_iso_invalid"));
    let escaped = fake.storage.iso(&RelativePath::parse("link.iso").unwrap()).await;
    assert!(matches!(escaped, Err(lar_domain::DomainError::Forbidden)));
}

#[tokio::test]
async fn makes_a_blank_disk_and_discards_it() {
    let fake = Fake::new();
    let disk = fake.storage.blank_disk(&name(), 32).await.unwrap();
    assert_eq!(disk, fake.dir.path().join("vms/debian/disk.qcow2"));
    assert!(fake.args().starts_with("create -f qcow2 "));
    assert!(fake.args().trim_end().ends_with("disk.qcow2 32G"));
    fake.storage.discard(&name()).await;
    assert!(!fake.dir.path().join("vms/debian").exists());
    fake.storage.discard(&name()).await; // already gone: no error
}

#[tokio::test]
async fn grows_but_never_shrinks() {
    let fake = Fake::new();
    let disk = fake.dir.path().join("d.qcow2");
    fake.storage.grow(&disk, 1).await.unwrap();
    assert!(!fake.args().contains("resize"));
    fake.storage.grow(&disk, 32).await.unwrap();
    assert!(fake.args().contains("resize"));
}

#[tokio::test]
async fn a_failed_release_lookup_is_a_download_failure() {
    let fake = Fake::new();
    let e = fake
        .storage
        .image_disk(
            &name(),
            lar_domain::vms::ReadyImage::HomeAssistant,
            &lar_domain::vms::HostArch::Aarch64,
            32,
            &|_| {},
            &|| {},
        )
        .await
        .unwrap_err();
    assert_eq!(e.code(), Some("vm_image_download_failed"));
}

/// Serves `body` once over plain HTTP and returns the URL.
async fn serve_once(body: &'static [u8]) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let (mut socket, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = socket.read(&mut buf).await;
        let head = format!(
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            body.len()
        );
        socket.write_all(head.as_bytes()).await.unwrap();
        socket.write_all(body).await.unwrap();
    });
    format!("http://{addr}/image.qcow2.xz")
}

#[tokio::test]
async fn downloads_with_progress() {
    let url = serve_once(&[7u8; 4096]).await;
    let dir = tempfile::tempdir().unwrap();
    let to: PathBuf = dir.path().join("image.qcow2.xz");
    let seen = Mutex::new(Vec::new());
    let http = super::http::client().unwrap();
    super::http::download(&http, &url, &to, &|p| seen.lock().unwrap().push(p))
        .await
        .unwrap();
    assert_eq!(std::fs::read(&to).unwrap().len(), 4096);
    let seen = seen.into_inner().unwrap();
    assert_eq!(seen.first(), Some(&None));
    assert_eq!(seen.last(), Some(&Some(100)));
}
