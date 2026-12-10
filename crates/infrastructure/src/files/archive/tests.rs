//! Round trips and hostile archives on a real temporary folder.

use std::fs;
use std::io::{Cursor, Write};

use lar_domain::DomainError;
use lar_domain::files::{ArchiveKind, Archiver, EntryKind, RelativePath};
use zip::write::SimpleFileOptions;

use super::LocalArchiver;

fn p(s: &str) -> RelativePath {
    RelativePath::parse(s).unwrap()
}

fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
    let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
    for (name, body) in files {
        zip.start_file(*name, SimpleFileOptions::default()).unwrap();
        zip.write_all(body).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

#[tokio::test]
async fn compress_then_extract_round_trips_folders_and_links() {
    let tmp = tempfile::tempdir().unwrap();
    fs::create_dir_all(tmp.path().join("D/Trip/sub")).unwrap();
    fs::write(tmp.path().join("D/Trip/sub/a.txt"), "hello").unwrap();
    fs::write(tmp.path().join("D/notes.txt"), "n").unwrap();
    std::os::unix::fs::symlink("/etc/passwd", tmp.path().join("D/Trip/link")).unwrap();
    let archiver = LocalArchiver::open(tmp.path()).unwrap();

    let zip = archiver
        .compress(&[p("D/Trip"), p("D/notes.txt")], &p("D/Archive.zip"))
        .await
        .unwrap();
    assert_eq!(zip.kind, EntryKind::File);
    let taken = archiver.compress(&[p("D/Trip")], &p("D/Archive.zip")).await;
    assert!(matches!(taken, Err(DomainError::Conflict(_))));

    let out = archiver
        .extract(&p("D/Archive.zip"), ArchiveKind::Zip, &p("D/Out"))
        .await
        .unwrap();
    assert_eq!(out.kind, EntryKind::Dir);
    assert_eq!(
        fs::read_to_string(tmp.path().join("D/Out/Trip/sub/a.txt")).unwrap(),
        "hello"
    );
    assert_eq!(
        fs::read_to_string(tmp.path().join("D/Out/notes.txt")).unwrap(),
        "n"
    );
    // Links are never recreated from an archive.
    assert!(fs::symlink_metadata(tmp.path().join("D/Out/Trip/link")).is_err());
}

#[tokio::test]
async fn hostile_names_stay_inside_the_new_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let body = zip_of(&[("../evil.txt", b"x"), ("/abs.txt", b"x"), ("ok/fine.txt", b"y")]);
    fs::write(tmp.path().join("bad.zip"), body).unwrap();
    let archiver = LocalArchiver::open(tmp.path()).unwrap();

    archiver
        .extract(&p("bad.zip"), ArchiveKind::Zip, &p("bad"))
        .await
        .unwrap();
    assert!(!tmp.path().join("evil.txt").exists());
    assert!(!tmp.path().join("bad/abs.txt").exists());
    assert_eq!(
        fs::read_to_string(tmp.path().join("bad/ok/fine.txt")).unwrap(),
        "y"
    );
}

#[tokio::test]
async fn extracts_tar_gz_and_cleans_up_broken_archives() {
    let tmp = tempfile::tempdir().unwrap();
    let mut tar = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    let mut header = tar::Header::new_gnu();
    header.set_size(3);
    header.set_mode(0o644);
    tar.append_data(&mut header, "dir/x.txt", &b"abc"[..]).unwrap();
    fs::write(
        tmp.path().join("t.tar.gz"),
        tar.into_inner().unwrap().finish().unwrap(),
    )
    .unwrap();
    fs::write(tmp.path().join("broken.zip"), "not a zip").unwrap();
    let archiver = LocalArchiver::open(tmp.path()).unwrap();

    archiver
        .extract(&p("t.tar.gz"), ArchiveKind::TarGz, &p("t"))
        .await
        .unwrap();
    assert_eq!(fs::read_to_string(tmp.path().join("t/dir/x.txt")).unwrap(), "abc");

    let broken = archiver
        .extract(&p("broken.zip"), ArchiveKind::Zip, &p("broken"))
        .await;
    assert!(matches!(broken, Err(DomainError::Invalid(_))));
    assert!(!tmp.path().join("broken").exists());
}

#[test]
fn stops_when_the_budget_runs_out() {
    let tmp = tempfile::tempdir().unwrap();
    fs::write(
        tmp.path().join("big.zip"),
        zip_of(&[("a", &[0; 1000]), ("b", &[0; 1000])]),
    )
    .unwrap();
    fs::create_dir(tmp.path().join("out")).unwrap();
    let err = super::unpack::unpack(
        &tmp.path().join("big.zip"),
        ArchiveKind::Zip,
        &tmp.path().join("out"),
        1500,
    )
    .unwrap_err();
    assert_eq!(err.kind(), std::io::ErrorKind::StorageFull);
}
