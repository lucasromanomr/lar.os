//! Tests of the PTY spawner against real pseudo-terminals.

use std::time::Duration;

use super::*;

async fn output_until_closed(shell: &dyn Shell) -> String {
    let mut out = Vec::new();
    while let Some(chunk) = tokio::time::timeout(Duration::from_secs(10), shell.read())
        .await
        .unwrap()
    {
        out.extend(chunk);
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[tokio::test]
async fn runs_a_command_and_reads_its_output() {
    let shell = PtyShellSpawner::with_command("/bin/sh", ["-c", "echo hello"])
        .spawn(TerminalSize::default())
        .await
        .unwrap();
    assert!(output_until_closed(shell.as_ref()).await.contains("hello"));
    assert_eq!(shell.wait().await, Some(0));
}

#[tokio::test]
async fn propagates_the_exit_code() {
    let shell = PtyShellSpawner::with_command("/bin/sh", ["-c", "exit 7"])
        .spawn(TerminalSize::default())
        .await
        .unwrap();
    output_until_closed(shell.as_ref()).await;
    assert_eq!(shell.wait().await, Some(7));
}

#[tokio::test]
async fn sends_input_and_applies_resize() {
    let shell = PtyShellSpawner::with_command("/bin/sh", Vec::<OsString>::new())
        .spawn(TerminalSize::default())
        .await
        .unwrap();
    shell.resize(TerminalSize::new(132, 43).unwrap()).unwrap();
    shell
        .write(b"stty size; echo typed-$((40+2)); exit 3\n".to_vec())
        .unwrap();
    let out = output_until_closed(shell.as_ref()).await;
    assert!(out.contains("43 132"), "{out}");
    assert!(out.contains("typed-42"), "{out}");
    assert_eq!(shell.wait().await, Some(3));
}

#[tokio::test]
async fn input_a_program_never_reads_is_capped() {
    let shell = PtyShellSpawner::with_command("/bin/sh", ["-c", "sleep 60"])
        .spawn(TerminalSize::default())
        .await
        .unwrap();
    let chunk = b"typed but never read\n".repeat(3000);
    // The kernel's terminal buffers take a little; the budget takes the rest.
    let mut sent = 0;
    let refused = loop {
        match shell.write(chunk.clone()) {
            Ok(()) => sent += chunk.len(),
            Err(e) => break e,
        }
        assert!(sent < 4 * MAX_PENDING_INPUT, "input was never refused");
    };
    assert!(matches!(refused, DomainError::RateLimited), "{refused}");
    assert!(matches!(
        shell.write(vec![b'x'; MAX_PENDING_INPUT + 1]),
        Err(DomainError::RateLimited)
    ));
}

#[tokio::test]
async fn dropping_a_running_shell_ends_it() {
    let shell = PtyShellSpawner::with_command("/bin/sh", ["-c", "sleep 60"])
        .spawn_blocking(TerminalSize::default())
        .unwrap();
    let mut exit = shell.exit.clone();
    drop(shell);
    tokio::time::timeout(Duration::from_secs(5), exit.wait_for(Option::is_some))
        .await
        .unwrap()
        .unwrap();
}

/// The pid a test command printed as `bg=<pid>`.
fn printed_pid(out: &str) -> Option<u32> {
    let rest = &out[out.find("bg=")? + 3..];
    let end = rest.find(|c: char| !c.is_ascii_digit())?;
    rest[..end].parse().ok()
}

/// Gone, or a zombie waiting for a parent that does not reap (as in containers).
fn is_gone(pid: u32) -> bool {
    std::fs::read_to_string(format!("/proc/{pid}/stat")).map_or(true, |stat| {
        stat.rsplit(')')
            .next()
            .is_some_and(|s| s.trim_start().starts_with('Z'))
    })
}

#[tokio::test]
async fn a_background_job_left_after_exit_is_ended() {
    let shell = PtyShellSpawner::with_command("/bin/sh", ["-c", "set -m; sleep 600 & echo bg=$!"])
        .spawn(TerminalSize::default())
        .await
        .unwrap();
    // The output ends only once nothing holds the terminal any more.
    let out = output_until_closed(shell.as_ref()).await;
    let pid = printed_pid(&out).unwrap();
    assert!(is_gone(pid), "{out}");
    assert_eq!(shell.wait().await, Some(0));
}

#[tokio::test]
async fn dropping_a_session_ends_stubborn_and_detached_jobs_and_the_reader() {
    // Everything ignores SIGHUP, and the job left the shell's session.
    let script = "trap '' HUP; setsid sh -c 'echo bg=$$; exec sleep 600' & sleep 600";
    let mut shell = PtyShellSpawner::with_command("/bin/sh", ["-c", script])
        .spawn_blocking(TerminalSize::default())
        .unwrap();
    let mut out = String::new();
    let pid = loop {
        let chunk = tokio::time::timeout(Duration::from_secs(10), shell.read())
            .await
            .unwrap()
            .unwrap();
        out.push_str(&String::from_utf8_lossy(&chunk));
        if let Some(pid) = printed_pid(&out) {
            break pid;
        }
    };
    let mut output = std::mem::replace(shell.output.get_mut(), mpsc::channel(1).1);
    drop(shell);
    // The reader thread ends, dropping its sender, once the terminal closes.
    tokio::time::timeout(Duration::from_secs(10), async {
        while output.recv().await.is_some() {}
    })
    .await
    .unwrap();
    assert!(is_gone(pid));
}
