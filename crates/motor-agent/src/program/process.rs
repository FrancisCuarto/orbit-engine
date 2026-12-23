//! Running someone else's program without leaving it behind: every child is registered, so
//! Stop, an error or closing Studio ends it together with anything it started.

use std::io::{self, BufRead, BufReader, Read};
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::clip;

const STDERR_LIMIT: u64 = 64 * 1024;

type SharedChild = Arc<Mutex<Child>>;

/// The programs running now; `None` once Studio is closing, when nothing may start.
static LIVE: Mutex<Option<Vec<SharedChild>>> = Mutex::new(Some(Vec::new()));

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Ends every program still running and refuses new ones. Studio calls it when it closes.
pub fn stop_all_programs() {
    for child in lock(&LIVE).take().into_iter().flatten() {
        end(&mut lock(&child));
    }
}

/// A command for `exe` that works from a graphical app: no console window on Windows, its own
/// process group elsewhere, and a `PATH` where a script finds the runtime installed next to it.
pub fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let dirs = exe.parent().map(Path::to_path_buf);
    if let Ok(joined) = std::env::join_paths(dirs.into_iter().chain(std::env::split_paths(&path))) {
        cmd.env("PATH", joined);
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(&mut cmd, 0);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut cmd, CREATE_NO_WINDOW);
    }
    cmd
}

/// Kills the program and what it started. Reaping happens only here or after a normal exit seen
/// by `try_wait`, so the process id is still ours when it is used.
fn end(child: &mut Child) {
    if matches!(child.try_wait(), Ok(Some(_))) {
        return;
    }
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(child.id()) {
        // SAFETY: a plain system call; the negative id names the group `command` created.
        unsafe { libc::kill(-pid, libc::SIGKILL) };
    }
    #[cfg(windows)]
    {
        let mut tree = command(Path::new("taskkill"));
        tree.args(["/T", "/F", "/PID", &child.id().to_string()]);
        let _ = tree.stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// A running program. Dropping it ends the program.
pub struct Proc {
    child: SharedChild,
    pub stdin: Option<ChildStdin>,
    stderr: Arc<Mutex<String>>,
}

impl Proc {
    /// Starts `cmd`. `on_line` runs on a reader thread for every line of output, and once with
    /// `None` when the output ends.
    pub fn start(
        cmd: &mut Command,
        mut on_line: impl FnMut(Option<String>) + Send + 'static,
    ) -> io::Result<Self> {
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = {
            // Held while starting, so closing Studio cannot miss a program that is just starting.
            let mut live = lock(&LIVE);
            let Some(live) = live.as_mut() else {
                return Err(io::Error::other("Studio is closing"));
            };
            let child = Arc::new(Mutex::new(cmd.spawn()?));
            live.push(child.clone());
            Proc {
                child,
                stdin: None,
                stderr: Arc::default(),
            }
        };
        let (stdin, stdout, stderr) = {
            let mut c = lock(&child.child);
            (c.stdin.take(), c.stdout.take(), c.stderr.take())
        };
        child.stdin = stdin;
        let (Some(stdout), Some(stderr)) = (stdout, stderr) else {
            return Err(io::Error::other("no output pipes"));
        };
        let log = child.stderr.clone();
        thread::Builder::new()
            .name("orbit-engine-program-err".into())
            .spawn(move || {
                let mut reader = BufReader::new(stderr);
                let mut text = Vec::new();
                let _ = reader.by_ref().take(STDERR_LIMIT).read_to_end(&mut text);
                lock(&log).push_str(&String::from_utf8_lossy(&text));
                // Keep the pipe moving: a full one would freeze the program.
                let _ = io::copy(&mut reader, &mut io::sink());
            })?;
        thread::Builder::new()
            .name("orbit-engine-program-out".into())
            .spawn(move || {
                let mut reader = BufReader::new(stdout);
                let mut line = Vec::new();
                while matches!(reader.read_until(b'\n', &mut line), Ok(n) if n > 0) {
                    on_line(Some(String::from_utf8_lossy(&line).trim().to_string()));
                    line.clear();
                }
                on_line(None);
            })?;
        Ok(child)
    }

    /// The exit code once the program ended by itself (`Some(None)`: it was killed).
    fn exit_code(&self) -> Option<Option<i32>> {
        let status = lock(&self.child).try_wait().ok()??;
        Some(status.code())
    }

    /// Waits up to `limit` for the program to end by itself.
    pub fn wait(&self, limit: Duration) -> Option<Option<i32>> {
        let start = Instant::now();
        loop {
            let code = self.exit_code();
            if code.is_some() || start.elapsed() >= limit {
                return code;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// What it wrote to its error output, without anything that looks like a secret.
    pub fn error_text(&self) -> String {
        scrub(&lock(&self.stderr))
    }
}

impl Drop for Proc {
    fn drop(&mut self) {
        end(&mut lock(&self.child));
        if let Some(live) = lock(&LIVE).as_mut() {
            live.retain(|c| !Arc::ptr_eq(c, &self.child));
        }
    }
}

/// How a short command ended.
pub struct Finished {
    pub code: Option<i32>,
    pub out: String,
    pub err: String,
}

/// Runs a short command to the end. `None` when it was cancelled or took longer than `limit`.
pub fn run(
    cmd: &mut Command,
    limit: Duration,
    cancel: &AtomicBool,
) -> io::Result<Option<Finished>> {
    let (tx, rx) = mpsc::channel();
    let proc = Proc::start(cmd, lines_to(tx))?;
    let start = Instant::now();
    let mut out = String::new();
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Some(line)) => {
                out.push_str(&line);
                out.push('\n');
            }
            Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        if cancel.load(Ordering::SeqCst) || start.elapsed() > limit {
            return Ok(None);
        }
    }
    let code = proc.wait(Duration::from_secs(5)).flatten();
    // The error output is read by another thread, which may be a moment behind.
    let patience = Instant::now() + Duration::from_millis(300);
    while proc.error_text().is_empty() && out.is_empty() && Instant::now() < patience {
        thread::sleep(Duration::from_millis(10));
    }
    Ok(Some(Finished {
        code,
        out,
        err: proc.error_text(),
    }))
}

fn lines_to(tx: Sender<Option<String>>) -> impl FnMut(Option<String>) + Send + 'static {
    move |line| {
        let _ = tx.send(line);
    }
}

/// Text fit for "Copy details": short, and without words that look like a key, a token or an
/// email address.
pub fn scrub(text: &str) -> String {
    let hidden = |word: &str| {
        word.contains('@')
            || ["sk-", "eyJ", "Bearer", "token=", "code="]
                .iter()
                .any(|mark| word.contains(mark))
    };
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            line.split(' ')
                .map(|word| if hidden(word) { "[hidden]" } else { word })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    clip(lines.join("\n").trim(), 2000)
}
