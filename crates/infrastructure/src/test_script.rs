//! Fixtures for tests that run stand-in executables.

use std::io::Write;
use std::path::Path;
use std::process::Command;

/// Installs a script fixture with executable permissions.
pub(crate) fn write(path: &Path, text: &str) {
    let mut source = tempfile::NamedTempFile::new_in(path.parent().unwrap()).unwrap();
    source.write_all(text.as_bytes()).unwrap();

    // The test process never holds a write descriptor on the executable, so a concurrent fork cannot cause ETXTBSY.
    let status = Command::new("install")
        .args(["-m", "755"])
        .arg(source.path())
        .arg(path)
        .status()
        .unwrap();
    assert!(
        status.success(),
        "install failed for {}: {status}",
        path.display()
    );
    source.close().unwrap();
}
