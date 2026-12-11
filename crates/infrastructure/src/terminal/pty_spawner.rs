use std::ffi::OsString;
use std::io::{ErrorKind, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lar_domain::DomainError;
use lar_domain::terminal::{MAX_PENDING_INPUT, Shell, ShellSpawner, TerminalSize};
use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, TryAcquireError, mpsc, watch};

use super::session_reaper::SessionReaper;

// A fork can briefly inherit another launch's slave before exec. A reaper
// matching that descriptor could signal the new shell during startup.
static SPAWN_LOCK: Mutex<()> = Mutex::new(());

/// What each queued input chunk costs on top of its bytes, so a flood of
/// one-byte frames cannot hold far more memory than the budget says.
const CHUNK_OVERHEAD: usize = 64;

/// Input on its way to the terminal, holding its share of the input budget
/// until the writer thread has written it.
type Input = (Vec<u8>, OwnedSemaphorePermit);

/// Starts shells in a real pseudo-terminal through `portable-pty`.
///
/// portable-pty is blocking, so each shell gets three plain threads: one reads
/// output, one writes input, one waits for the process. Channels connect them
/// to async code. When the session ends (the shell exits or the session is
/// dropped) a [`SessionReaper`] ends every process left on the terminal, so the
/// reading thread always sees the terminal close and every thread ends.
#[derive(Debug, Clone)]
pub struct PtyShellSpawner {
    program: PathBuf,
    args: Vec<OsString>,
}

impl PtyShellSpawner {
    /// The server user's shell: `$SHELL`, else `/bin/bash`, else `/bin/sh`.
    pub fn login_shell() -> Self {
        let program = std::env::var_os("SHELL")
            .filter(|s| !s.is_empty())
            .map(PathBuf::from)
            .or_else(|| Some(PathBuf::from("/bin/bash")).filter(|p| p.exists()))
            .unwrap_or_else(|| "/bin/sh".into());
        Self::with_command(program, Vec::<OsString>::new())
    }

    /// Runs a fixed command instead of the shell, for tests.
    pub fn with_command(
        program: impl Into<PathBuf>,
        args: impl IntoIterator<Item = impl Into<OsString>>,
    ) -> Self {
        Self {
            program: program.into(),
            args: args.into_iter().map(Into::into).collect(),
        }
    }

    fn spawn_blocking(&self, size: TerminalSize) -> Result<PtyShell, DomainError> {
        let spawning = SPAWN_LOCK.lock().map_err(|_| pty_err("spawn lock poisoned"))?;
        let pair = native_pty_system().openpty(pty_size(size)).map_err(pty_err)?;

        let mut cmd = CommandBuilder::new(&self.program);
        cmd.args(&self.args);
        cmd.env("TERM", "xterm-256color");
        cmd.cwd(
            std::env::var_os("HOME")
                .filter(|h| Path::new(h).is_dir())
                .unwrap_or_else(|| "/".into()),
        );
        let mut child = pair.slave.spawn_command(cmd).map_err(pty_err)?;
        // The parent must not keep the slave open, or reads never see the terminal close.
        drop(pair.slave);
        drop(spawning);
        let leader = child
            .process_id()
            .and_then(|pid| i32::try_from(pid).ok())
            .ok_or_else(|| pty_err("the shell has no process id"))?;
        let reaper = || {
            let master = pair.master.try_clone_reader().map_err(pty_err)?;
            Ok::<_, DomainError>(SessionReaper::new(leader, pair.master.tty_name(), master))
        };
        let (exit_reaper, drop_reaper) = (reaper()?, reaper()?);

        let reader = pair.master.try_clone_reader().map_err(pty_err)?;
        let writer = pair.master.take_writer().map_err(pty_err)?;
        let (out_tx, out_rx) = mpsc::channel(64);
        // Unbounded by count, bounded by bytes: every chunk holds permits of
        // `input_budget` (see `PtyShell::write`).
        let (in_tx, in_rx) = mpsc::unbounded_channel();
        let (exit_tx, exit_rx) = watch::channel(None);

        let started = thread("lar-pty-wait", move || {
            let code = match child.wait() {
                Ok(status) if status.signal().is_none() => i32::try_from(status.exit_code()).ok(),
                _ => None,
            };
            let _ = exit_tx.send(Some(code));
            // Background jobs would keep the terminal, and the reader, alive.
            exit_reaper.run();
        })
        .and_then(|()| thread("lar-pty-read", move || read_loop(reader, out_tx)))
        .and_then(|()| thread("lar-pty-write", move || write_loop(writer, in_rx)));
        let shell = PtyShell {
            master: Mutex::new(pair.master),
            reaper: Mutex::new(Some(drop_reaper)),
            output: tokio::sync::Mutex::new(out_rx),
            input: in_tx,
            input_budget: Arc::new(Semaphore::new(MAX_PENDING_INPUT)),
            exit: exit_rx,
        };
        // On a failed thread start, dropping `shell` ends what already started.
        started.map(|()| shell)
    }
}

#[async_trait]
impl ShellSpawner for PtyShellSpawner {
    async fn spawn(&self, size: TerminalSize) -> Result<Box<dyn Shell>, DomainError> {
        let this = self.clone();
        let shell = tokio::task::spawn_blocking(move || this.spawn_blocking(size))
            .await
            .map_err(|e| DomainError::external("pty", e))??;
        Ok(Box::new(shell))
    }
}

fn pty_size(size: TerminalSize) -> PtySize {
    PtySize {
        rows: size.rows(),
        cols: size.cols(),
        pixel_width: 0,
        pixel_height: 0,
    }
}

fn pty_err(e: impl std::fmt::Display) -> DomainError {
    DomainError::external("pty", e)
}

fn gone() -> DomainError {
    DomainError::Conflict("the shell has exited".into())
}

fn thread(name: &str, f: impl FnOnce() + Send + 'static) -> Result<(), DomainError> {
    std::thread::Builder::new()
        .name(name.into())
        .spawn(f)
        .map(drop)
        .map_err(|e| DomainError::external("pty", e))
}

fn read_loop(mut reader: Box<dyn Read + Send>, out: mpsc::Sender<Vec<u8>>) {
    let mut buf = [0u8; 8192];
    loop {
        let n = match reader.read(&mut buf) {
            Ok(n @ 1..) => n,
            Err(e) if e.kind() == ErrorKind::Interrupted => continue,
            // Linux reports the closed terminal as EIO.
            _ => break,
        };
        if out.blocking_send(buf[..n].to_vec()).is_err() {
            break;
        }
    }
}

fn write_loop(mut writer: Box<dyn Write + Send>, mut input: mpsc::UnboundedReceiver<Input>) {
    // The permit goes back to the budget only once its bytes are written.
    while let Some((bytes, _permit)) = input.blocking_recv() {
        if writer.write_all(&bytes).and_then(|()| writer.flush()).is_err() {
            break;
        }
    }
}

struct PtyShell {
    master: Mutex<Box<dyn MasterPty + Send>>,
    /// Ends the terminal's processes when the session is dropped while the
    /// shell still runs.
    reaper: Mutex<Option<SessionReaper>>,
    output: tokio::sync::Mutex<mpsc::Receiver<Vec<u8>>>,
    input: mpsc::UnboundedSender<Input>,
    /// Bytes of input not yet written to the terminal, at most `MAX_PENDING_INPUT`.
    input_budget: Arc<Semaphore>,
    exit: watch::Receiver<Option<Option<i32>>>,
}

#[async_trait]
impl Shell for PtyShell {
    async fn read(&self) -> Option<Vec<u8>> {
        self.output.lock().await.recv().await
    }

    fn write(&self, bytes: Vec<u8>) -> Result<(), DomainError> {
        if bytes.is_empty() {
            return Ok(());
        }
        let cost = u32::try_from(bytes.len().saturating_add(CHUNK_OVERHEAD)).unwrap_or(u32::MAX);
        let permit = match Arc::clone(&self.input_budget).try_acquire_many_owned(cost) {
            Ok(permit) => permit,
            Err(TryAcquireError::NoPermits) => return Err(DomainError::RateLimited),
            Err(TryAcquireError::Closed) => return Err(gone()),
        };
        self.input.send((bytes, permit)).map_err(|_| gone())
    }

    fn resize(&self, size: TerminalSize) -> Result<(), DomainError> {
        let master = self
            .master
            .lock()
            .map_err(|_| DomainError::external("pty", "lock poisoned"))?;
        master
            .resize(pty_size(size))
            .map_err(|e| DomainError::external("pty", e))
    }

    async fn wait(&self) -> Option<i32> {
        let mut exit = self.exit.clone();
        // An Err means the wait thread is gone without a status: report "no code".
        exit.wait_for(Option::is_some)
            .await
            .ok()
            .and_then(|code| code.flatten())
    }
}

impl Drop for PtyShell {
    fn drop(&mut self) {
        // Once the shell exited, the wait thread reaps what it left behind.
        if self.exit.borrow().is_some() {
            return;
        }
        let Some(reaper) = self.reaper.get_mut().ok().and_then(Option::take) else {
            return;
        };
        // The grace period blocks, so it gets a thread of its own.
        // shortcut: if the system is out of threads the processes survive;
        // nothing else would work then either.
        let _ = std::thread::Builder::new()
            .name("lar-pty-reap".into())
            .spawn(move || reaper.run());
    }
}

#[cfg(test)]
#[path = "pty_spawner_tests.rs"]
mod tests;
