//! End-to-end transport fixture used by scripts/test-package-delta.sh.
use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use axum::{Router, routing::get};
use lar_domain::updates::{DeltaRef, PackageFetcher, PackageRef, Version};

use super::{HttpPackageFetcher, tests::Recorded};

#[tokio::test]
#[ignore = "requires zstd, gzip and an isolated package fixture"]
async fn differential_download_and_fallback() {
    let root = PathBuf::from(std::env::var_os("LAR_DELTA_TEST_ROOT").unwrap());
    let prefix = root.join("installed");
    let name = "lar-1.1.0-x86_64";
    let patch_name = format!("{name}.from-1.0.0.zst");
    let file_name = format!("{name}.tar.gz");
    let full = fs::read(root.join(&file_name)).unwrap();
    let sum = fs::read(root.join(format!("{file_name}.sha256"))).unwrap();
    let patch_sum = fs::read(root.join(format!("{patch_name}.sha256"))).unwrap();
    let patch = fs::read(root.join(&patch_name)).unwrap();
    assert!(patch.len() < full.len());
    let full_count = Arc::new(AtomicUsize::new(0));
    let delta_count = Arc::new(AtomicUsize::new(0));
    let (all, deltas) = (full_count.clone(), delta_count.clone());
    let copy = full.clone();
    let app = Router::new()
        .route("/sum", get(move || async move { sum }))
        .route("/patch-sum", get(move || async move { patch_sum }))
        .route(
            "/patch",
            get(move || async move {
                deltas.fetch_add(1, Ordering::SeqCst);
                patch
            }),
        )
        .route("/bad-patch", get(|| async { "truncated" }))
        .route(
            "/full",
            get(move || async move {
                all.fetch_add(1, Ordering::SeqCst);
                copy
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", listener.local_addr().unwrap());
    let task = tokio::spawn(async move { axum::serve(listener, app).await });
    let dir = tempfile::tempdir().unwrap();
    let mut fetcher = HttpPackageFetcher::new(dir.path()).unwrap();
    fetcher.prefix = prefix.clone();
    let mut package = PackageRef {
        version: Version::parse("1.1.0").unwrap(),
        file_name,
        top_dir: name.into(),
        archive_url: format!("{base}/full"),
        checksum_url: format!("{base}/sum"),
        delta: Some(DeltaRef {
            file_name: patch_name,
            url: format!("{base}/patch"),
            checksum_url: format!("{base}/patch-sum"),
        }),
    };
    for (downloads, patches) in [(0, 1), (0, 2), (1, 2), (2, 2)] {
        match (downloads, patches) {
            (0, 2) => {
                fs::rename(prefix.join("web"), prefix.join("web.bundled")).unwrap();
                fs::create_dir(prefix.join("web")).unwrap();
                fs::write(prefix.join("web/lar-web-version.txt"), "1.0.0 1").unwrap();
            }
            (1, _) => package.delta.as_mut().unwrap().url = format!("{base}/bad-patch"),
            (2, _) => {
                fs::write(prefix.join("bin/lar"), "changed").unwrap();
                package.delta.as_mut().unwrap().url = format!("{base}/patch");
            }
            _ => {}
        }
        let path = fetcher.fetch(&package, &mut Recorded::default()).await.unwrap();
        assert_eq!(fs::read(&path).unwrap(), full);
        assert_eq!(full_count.load(Ordering::SeqCst), downloads);
        assert_eq!(delta_count.load(Ordering::SeqCst), patches);
        fs::remove_file(path).unwrap();
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(), 0);
    }
    task.abort();
}
