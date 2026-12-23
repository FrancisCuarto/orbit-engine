//! Running someone else's program without leaving it behind: every child is registered, so
//! Stop, an error or closing Studio ends it together with anything it started.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use crate::clip;

const STDERR_LIMIT: usize = 64 * 1024;
/// How long to wait for output that may still be on its way from a program that ended.
pub const OUTPUT_PATIENCE: Duration = Duration::from_millis(500);

/// What ending a program ends with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Everything it started.
    Everything,
    /// Only itself, asking first: a sign-in may have opened the person's browser.
    Itself,
}

struct Running {
    child: Child,
    reach: Reach,
    /// Its process id is no longer ours.
    reaped: bool,
}

type SharedChild = Arc<Mutex<Running>>;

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
/// process group elsewhere, a `PATH` where a script finds its runtime, and never the folder
/// Studio was started from, which may be a downloaded game.
pub fn command(exe: &Path) -> Command {
    let mut cmd = Command::new(exe);
    let home = exe.parent().filter(|dir| dir.is_absolute());
    let dirs = home.map(Path::to_path_buf).into_iter();
    if let Ok(joined) = std::env::join_paths(dirs.chain(super::search_dirs())) {
        cmd.env("PATH", joined);
    }
    if let Some(dir) = home {
        cmd.current_dir(dir);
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

/// The exit code once the program ended by itself (`Some(None)`: a signal ended it). It is not
/// reaped, so its process id, which also names its group, stays ours until [`end`].
#[cfg(unix)]
fn exit_code(running: &mut Running) -> Option<Option<i32>> {
    if running.reaped {
        return Some(None);
    }
    // SAFETY: plain system call; all zeros is a valid `siginfo_t`, which it fills in.
    let info = unsafe {
        let mut info: libc::siginfo_t = std::mem::zeroed();
        let flags = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
        if libc::waitid(libc::P_PID, running.child.id() as _, &mut info, flags) != 0
            || info.si_pid() == 0
        {
            return None;
        }
        info
    };
    // SAFETY: `waitid` filled in the fields of an ended child.
    Some((info.si_code == libc::CLD_EXITED).then(|| unsafe { info.si_status() }))
}

#[cfg(not(unix))]
fn exit_code(running: &mut Running) -> Option<Option<i32>> {
    Some(running.child.try_wait().ok()??.code())
}

/// Ends the program and, by its [`Reach`], what it started, even if it ended before.
fn end(running: &mut Running) {
    if running.reaped {
        return;
    }
    #[cfg(unix)]
    if let Ok(pid) = i32::try_from(running.child.id()) {
        // SAFETY: plain system calls; the child is not reaped, so the id is still its own. The
        // negative id names the group `command` created.
        match running.reach {
            Reach::Everything => unsafe {
                libc::kill(-pid, libc::SIGKILL);
            },
            Reach::Itself => {
                unsafe { libc::kill(pid, libc::SIGTERM) };
                let start = Instant::now();
                while exit_code(running).is_none() && start.elapsed() < Duration::from_secs(1) {
                    thread::sleep(Duration::from_millis(10));
                }
            }
        }
    }
    // shortcut: on Windows, what a program leaves behind when it crashes by itself is not found;
    // use a Job Object if one that starts others is ever supported.
    #[cfg(windows)]
    {
        let mut tree = command(Path::new("taskkill"));
        tree.args(["/F", "/PID", &running.child.id().to_string()]);
        if running.reach == Reach::Everything {
            tree.arg("/T");
        }
        let _ = tree.stdout(Stdio::null()).stderr(Stdio::null()).status();
    }
    let _ = running.child.kill();
    let _ = running.child.wait();
    running.reaped = true;
}

/// What the program wrote to its error output, and whether that is all.
#[derive(Default)]
struct ErrorOutput {
    text: Vec<u8>,
    ended: bool,
}

/// A running program. Dropping it ends the program.
pub struct Proc {
    child: SharedChild,
    /// What is sent here goes to its standard input, which closes when this is dropped.
    pub stdin: Option<Sender<Vec<u8>>>,
    stderr: Arc<Mutex<ErrorOutput>>,
}

impl Proc {
    /// Starts `cmd`. `on_line` runs on a reader thread for every line of output, and once with
    /// `None` when the output ends.
    pub fn start(
        cmd: &mut Command,
        reach: Reach,
        mut on_line: impl FnMut(Option<String>) + Send + 'static,
    ) -> io::Result<Self> {
        // A `.cmd` only starts the real program: ending it alone would leave that one running.
        let shim = Path::new(cmd.get_program()).extension() == Some("cmd".as_ref());
        let reach = if shim { Reach::Everything } else { reach };
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let mut child = {
            // Held while starting, so closing Studio cannot miss a program that is just starting.
            let mut live = lock(&LIVE);
            let Some(live) = live.as_mut() else {
                return Err(io::Error::other("Studio is closing"));
            };
            let child = Arc::new(Mutex::new(Running {
                child: cmd.spawn()?,
                reach,
                reaped: false,
            }));
            live.push(child.clone());
            Proc {
                child,
                stdin: None,
                stderr: Arc::default(),
            }
        };
        let (stdin, stdout, stderr) = {
            let c = &mut lock(&child.child).child;
            (c.stdin.take(), c.stdout.take(), c.stderr.take())
        };
        let (Some(mut stdin), Some(stdout), Some(mut stderr)) = (stdin, stdout, stderr) else {
            return Err(io::Error::other("no output pipes"));
        };
        // Written from another thread: a program that stops reading must not hold up Stop.
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        thread::Builder::new()
            .name("orbit-engine-program-in".into())
            .spawn(move || {
                for bytes in rx {
                    // It fails when the program ended, which the reader reports.
                    if stdin
                        .write_all(&bytes)
                        .and_then(|()| stdin.flush())
                        .is_err()
                    {
                        return;
                    }
                }
            })?;
        child.stdin = Some(tx);
        let log = child.stderr.clone();
        thread::Builder::new()
            .name("orbit-engine-program-err".into())
            .spawn(move || {
                let mut part = [0; 4096];
                // Read to the end even past the limit: a full pipe would freeze the program.
                while let Ok(n @ 1..) = stderr.read(&mut part) {
                    let text = &mut lock(&log).text;
                    let room = STDERR_LIMIT.saturating_sub(text.len());
                    text.extend_from_slice(&part[..n.min(room)]);
                }
                lock(&log).ended = true;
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

    /// Waits up to `limit` for the program to end by itself.
    pub fn wait(&self, limit: Duration) -> Option<Option<i32>> {
        let start = Instant::now();
        loop {
            let code = exit_code(&mut lock(&self.child));
            if code.is_some() || start.elapsed() >= limit {
                return code;
            }
            thread::sleep(Duration::from_millis(10));
        }
    }

    /// What it wrote to its error output, without anything that looks like a secret.
    /// Once the program ended, it is all there or a moment behind.
    pub fn error_text(&self) -> String {
        let start = Instant::now();
        while !lock(&self.stderr).ended && start.elapsed() < OUTPUT_PATIENCE {
            thread::sleep(Duration::from_millis(5));
        }
        scrub(&String::from_utf8_lossy(&lock(&self.stderr).text))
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
    reach: Reach,
    limit: Duration,
    cancel: &AtomicBool,
) -> io::Result<Option<Finished>> {
    let (tx, rx) = mpsc::channel();
    let proc = Proc::start(cmd, reach, lines_to(tx))?;
    let start = Instant::now();
    let (mut out, mut heard) = (String::new(), Instant::now());
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(Some(line)) => {
                out.push_str(&line);
                out.push('\n');
                heard = Instant::now();
            }
            Ok(None) | Err(RecvTimeoutError::Disconnected) => break,
            // It ended, but something it started (a browser) still holds its output.
            Err(RecvTimeoutError::Timeout) => {
                if heard.elapsed() > OUTPUT_PATIENCE && proc.wait(Duration::ZERO).is_some() {
                    break;
                }
            }
        }
        if cancel.load(Ordering::SeqCst) || start.elapsed() > limit {
            return Ok(None);
        }
    }
    let code = proc.wait(Duration::from_secs(5)).flatten();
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
    // Long runs of letters and digits mixed: tokens, whatever their maker calls them.
    let opaque = |word: &str| {
        word.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
            .any(|run| {
                run.len() >= 24
                    && run.bytes().any(|b| b.is_ascii_digit())
                    && run.bytes().any(|b| b.is_ascii_alphabetic())
            })
    };
    let hidden = |word: &str| {
        word.contains('@')
            || ["sk-", "eyJ", "token=", "code="]
                .iter()
                .any(|mark| word.contains(mark))
            || opaque(word)
    };
    let mut after_bearer = false;
    let lines: Vec<String> = text
        .lines()
        .map(|line| {
            line.split(' ')
                .map(|word| {
                    let hide = std::mem::take(&mut after_bearer) || hidden(word);
                    after_bearer = word.to_ascii_lowercase().ends_with("bearer");
                    if hide {
                        "[hidden]"
                    } else {
                        word
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    clip(lines.join("\n").trim(), 2000)
}
