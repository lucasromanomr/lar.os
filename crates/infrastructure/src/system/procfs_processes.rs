use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::system::{ProcessInfo, ProcessProbe};
use tokio::sync::Mutex;

use super::procfs_metrics::{bad, parse_cpu_times, percent};

/// Lists processes from `/proc/<pid>` and names their owners from `/etc/passwd`.
/// Keeps each process's CPU time from the previous listing to compute shares.
#[derive(Debug)]
pub struct ProcfsProcessProbe {
    proc_root: PathBuf,
    passwd_file: PathBuf,
    previous: Arc<Mutex<Option<Ticks>>>,
}

impl Default for ProcfsProcessProbe {
    fn default() -> Self {
        Self::with_roots("/proc", "/etc/passwd")
    }
}

impl ProcfsProcessProbe {
    /// Points the probe at other roots, for tests or a container with the host's /proc mounted.
    pub fn with_roots(proc_root: impl Into<PathBuf>, passwd_file: impl Into<PathBuf>) -> Self {
        Self {
            proc_root: proc_root.into(),
            passwd_file: passwd_file.into(),
            previous: Arc::new(Mutex::new(None)),
        }
    }
}

#[async_trait]
impl ProcessProbe for ProcfsProcessProbe {
    async fn processes(&self) -> Result<Vec<ProcessInfo>, DomainError> {
        // The guard moves into the blocking task so a cancelled caller still
        // records this listing's ticks and the next call never overlaps it.
        let mut previous = self.previous.clone().lock_owned().await;
        let (proc_root, passwd_file) = (self.proc_root.clone(), self.passwd_file.clone());
        tokio::task::spawn_blocking(move || {
            let (list, ticks) = scan(&proc_root, &passwd_file, previous.take())?;
            *previous = Some(ticks);
            Ok(list)
        })
        .await
        .map_err(|e| DomainError::external("process scan", e))?
    }
}

/// Machine-wide jiffies and each process's user+system jiffies at one listing.
/// Each pid also keeps its start time: the kernel reuses pids, and a delta is
/// only meaningful between two readings of the same process.
#[derive(Debug, Default)]
struct Ticks {
    machine: u64,
    by_pid: HashMap<u32, (u64, u64)>,
}

fn scan(
    proc_root: &Path,
    passwd_file: &Path,
    prev: Option<Ticks>,
) -> Result<(Vec<ProcessInfo>, Ticks), DomainError> {
    let stat = std::fs::read_to_string(proc_root.join("stat")).map_err(|e| DomainError::Read {
        what: "cpu",
        reason: e.to_string(),
    })?;
    let machine = parse_cpu_times(&stat)
        .first()
        .map(|c| c.total)
        .ok_or_else(|| bad("cpu"))?;
    let users = std::fs::read_to_string(passwd_file)
        .map(|raw| parse_passwd(&raw))
        .unwrap_or_default();
    let prev = prev.unwrap_or_default();
    let machine_delta = if prev.machine == 0 {
        0
    } else {
        machine.saturating_sub(prev.machine)
    };

    let entries = std::fs::read_dir(proc_root).map_err(|e| DomainError::Read {
        what: "processes",
        reason: e.to_string(),
    })?;
    let mut list = Vec::new();
    let mut by_pid = HashMap::with_capacity(prev.by_pid.len());
    for entry in entries.flatten() {
        let Some(pid) = entry.file_name().to_str().and_then(|s| s.parse::<u32>().ok()) else {
            continue;
        };
        // A process that exits mid-scan just drops out of the list.
        let Some(p) = read_process(&entry.path()) else {
            continue;
        };
        let cpu_percent = match prev.by_pid.get(&pid) {
            Some(&(started, before)) if started == p.started => {
                percent(p.ticks.saturating_sub(before), machine_delta)
            }
            _ => 0.0,
        };
        by_pid.insert(pid, (p.started, p.ticks));
        let user = match p.uid {
            Some(uid) => users.get(&uid).cloned().unwrap_or_else(|| uid.to_string()),
            None => String::new(),
        };
        let command = if p.command.is_empty() {
            format!("[{}]", p.name)
        } else {
            p.command
        };
        list.push(ProcessInfo {
            pid,
            name: p.name,
            user,
            cpu_percent,
            memory_bytes: p.rss_bytes,
            command,
        });
    }
    Ok((list, Ticks { machine, by_pid }))
}

#[derive(Debug, PartialEq, Eq)]
struct RawProcess {
    name: String,
    ticks: u64,
    started: u64,
    uid: Option<u32>,
    rss_bytes: u64,
    command: String,
}

fn read_process(dir: &Path) -> Option<RawProcess> {
    // Read as bytes: the kernel cuts names at 15 bytes, possibly mid-character,
    // and a name that is not valid UTF-8 must not hide the process.
    let stat = std::fs::read(dir.join("stat")).ok()?;
    let (name, ticks, started) = parse_stat(&String::from_utf8_lossy(&stat))?;
    let status = std::fs::read(dir.join("status")).ok()?;
    let (uid, rss_bytes) = parse_status(&String::from_utf8_lossy(&status));
    let command = std::fs::read(dir.join("cmdline"))
        .map(|raw| parse_cmdline(&raw))
        .unwrap_or_default();
    Some(RawProcess {
        name,
        ticks,
        started,
        uid,
        rss_bytes,
        command,
    })
}

/// Name, utime+stime and start time from `/proc/<pid>/stat`. The name sits in parentheses
/// and may itself contain spaces or parentheses, so fields count from the last `)`.
pub(super) fn parse_stat(raw: &str) -> Option<(String, u64, u64)> {
    let open = raw.find('(')?;
    let close = raw.rfind(')')?;
    let name = raw.get(open + 1..close)?.to_owned();
    // After `)`: state is field 3; utime and stime are fields 14 and 15, starttime 22.
    let mut f = raw.get(close + 1..)?.split_whitespace().skip(11);
    let utime: u64 = f.next()?.parse().ok()?;
    let stime: u64 = f.next()?.parse().ok()?;
    let started: u64 = f.nth(6)?.parse().ok()?;
    Some((name, utime + stime, started))
}

/// Real uid and resident memory from `/proc/<pid>/status`.
pub(super) fn parse_status(raw: &str) -> (Option<u32>, u64) {
    let field = |key: &str| raw.lines().find_map(|l| l.strip_prefix(key));
    let uid = field("Uid:").and_then(|v| v.split_whitespace().next()?.parse().ok());
    let rss = field("VmRSS:")
        .and_then(|v| v.trim().strip_suffix("kB")?.trim().parse::<u64>().ok())
        .map_or(0, |kib| kib * 1024);
    (uid, rss)
}

/// Longest command line kept per process, in bytes.
// shortcut: long command lines are cut at 1 KiB; serve the full line from a per-pid route if the UI needs it.
const MAX_COMMAND: usize = 1024;

/// Arguments are NUL-separated; joined with spaces for display.
fn parse_cmdline(raw: &[u8]) -> String {
    let raw = raw.get(..MAX_COMMAND).unwrap_or(raw);
    let mut command = raw
        .split(|b| *b == 0)
        .filter(|arg| !arg.is_empty())
        .map(String::from_utf8_lossy)
        .collect::<Vec<_>>()
        .join(" ");
    command.truncate(command.trim_end().len());
    command
}

fn parse_passwd(raw: &str) -> HashMap<u32, String> {
    raw.lines()
        .filter_map(|l| {
            let mut f = l.split(':');
            let name = f.next()?;
            let uid = f.nth(1)?.parse().ok()?;
            Some((uid, name.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stat_line(name: &str, utime: u64, stime: u64) -> String {
        stat_line_started(name, utime, stime, 100)
    }

    fn stat_line_started(name: &str, utime: u64, stime: u64, started: u64) -> String {
        format!(
            "42 ({name}) S 1 42 42 0 -1 4194560 100 0 0 0 {utime} {stime} 0 0 20 0 1 0 {started} 1000 50\n"
        )
    }

    #[test]
    fn stat_handles_odd_names() {
        assert_eq!(
            parse_stat(&stat_line("my (odd) app", 7, 3)),
            Some(("my (odd) app".into(), 10, 100))
        );
        assert_eq!(parse_stat("42 (x) S 1"), None);
    }

    #[test]
    fn status_and_cmdline() {
        let status = "Name:\tbash\nUid:\t1000\t1000\t1000\t1000\nVmRSS:\t   2048 kB\n";
        assert_eq!(parse_status(status), (Some(1000), 2048 * 1024));
        assert_eq!(parse_status("Name:\tkthreadd\nUid:\t0\t0\t0\t0\n"), (Some(0), 0));
        assert_eq!(parse_cmdline(b"/usr/bin/bash\0-l\0\0"), "/usr/bin/bash -l");
        assert_eq!(parse_cmdline(b""), "");
        assert_eq!(parse_cmdline(&[b'a'; 5000]).len(), MAX_COMMAND);
    }

    #[test]
    fn passwd_maps_uids() {
        let users = parse_passwd(
            "root:x:0:0:root:/root:/bin/sh\nbad line\nlucas:x:1000:1000::/home/lucas:/bin/bash\n",
        );
        assert_eq!(users.get(&0).map(String::as_str), Some("root"));
        assert_eq!(users.get(&1000).map(String::as_str), Some("lucas"));
        assert_eq!(users.len(), 2);
    }

    fn write_process(root: &Path, pid: u32, name: &str, ticks: u64, uid: u32, cmdline: &[u8]) {
        write_started(root, pid, name, ticks, 100, uid, cmdline);
    }

    fn write_started(root: &Path, pid: u32, name: &str, ticks: u64, started: u64, uid: u32, cmdline: &[u8]) {
        let dir = root.join(pid.to_string());
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("stat"), stat_line_started(name, ticks, 0, started)).unwrap();
        std::fs::write(
            dir.join("status"),
            format!("Name:\t{name}\nUid:\t{uid}\t{uid}\t{uid}\t{uid}\nVmRSS:\t4 kB\n"),
        )
        .unwrap();
        std::fs::write(dir.join("cmdline"), cmdline).unwrap();
    }

    #[tokio::test]
    async fn lists_a_fake_proc_tree() {
        let dir = tempfile::tempdir().unwrap();
        let proc_root = dir.path().join("proc");
        std::fs::create_dir_all(proc_root.join("self")).unwrap();
        let passwd = dir.path().join("passwd");
        std::fs::write(&passwd, "root:x:0:0::/root:/bin/sh\n").unwrap();
        std::fs::write(proc_root.join("stat"), "cpu  100 0 0 900 0 0 0 0 0 0\n").unwrap();
        write_process(&proc_root, 1, "init", 10, 0, b"/sbin/init\0");
        write_process(&proc_root, 2, "kthreadd", 0, 0, b"");
        write_process(&proc_root, 77, "app", 50, 1000, b"app\0--serve\0");

        let probe = ProcfsProcessProbe::with_roots(&proc_root, &passwd);
        let mut first = probe.processes().await.unwrap();
        first.sort_by_key(|p| p.pid);
        assert_eq!(first.len(), 3);
        assert!(first.iter().all(|p| p.cpu_percent == 0.0));
        assert_eq!(first[0].user, "root");
        assert_eq!(first[1].command, "[kthreadd]");
        assert_eq!(first[2].user, "1000");
        assert_eq!(first[2].command, "app --serve");
        assert_eq!(first[2].memory_bytes, 4096);

        // The machine advances 1000 jiffies; the app uses 250 of them.
        std::fs::write(proc_root.join("stat"), "cpu  600 0 0 1400 0 0 0 0 0 0\n").unwrap();
        write_process(&proc_root, 77, "app", 300, 1000, b"app\0");
        std::fs::remove_dir_all(proc_root.join("2")).unwrap();
        let second = probe.processes().await.unwrap();
        let app = second.iter().find(|p| p.pid == 77).unwrap();
        assert_eq!(app.cpu_percent, 25.0);
        assert_eq!(second.len(), 2);
    }

    #[tokio::test]
    async fn reused_pids_and_non_utf8_names() {
        let dir = tempfile::tempdir().unwrap();
        let proc_root = dir.path().join("proc");
        std::fs::create_dir_all(&proc_root).unwrap();
        let passwd = dir.path().join("passwd");
        std::fs::write(proc_root.join("stat"), "cpu  100 0 0 900 0 0 0 0 0 0\n").unwrap();
        write_started(&proc_root, 77, "old", 10, 100, 0, b"");
        let probe = ProcfsProcessProbe::with_roots(&proc_root, &passwd);
        probe.processes().await.unwrap();

        // Same pid, new process: no delta against the old one's ticks.
        std::fs::write(proc_root.join("stat"), "cpu  600 0 0 1400 0 0 0 0 0 0\n").unwrap();
        write_started(&proc_root, 77, "new", 500, 900, 0, b"");
        // A name cut by the kernel in the middle of `é` is still listed.
        let cut = proc_root.join("78");
        std::fs::create_dir_all(&cut).unwrap();
        let mut stat = b"78 (aaaaaaaaaaaaaa\xc3) S".to_vec();
        stat.extend_from_slice(b" 1 78 78 0 -1 0 0 0 0 0 1 1 0 0 20 0 1 0 5 1000 50\n");
        std::fs::write(cut.join("stat"), stat).unwrap();
        std::fs::write(
            cut.join("status"),
            b"Name:\taaaaaaaaaaaaaa\xc3\nUid:\t0\t0\t0\t0\n",
        )
        .unwrap();

        let list = probe.processes().await.unwrap();
        let reused = list.iter().find(|p| p.pid == 77).unwrap();
        assert_eq!(reused.name, "new");
        assert_eq!(reused.cpu_percent, 0.0);
        let odd = list.iter().find(|p| p.pid == 78).unwrap();
        assert!(odd.name.starts_with("aaaaaaaaaaaaaa"));
    }
}
