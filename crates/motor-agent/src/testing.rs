//! A scripted provider for tests: a real HTTP server on 127.0.0.1 that answers each
//! connection with the next [`FakeResponse`] and records what it received.
//!
//! [`FakeProgram`] does the same for the programs people have (Claude Code, Codex).
//!
//! Nothing here talks to the internet or needs a key or an account.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// One scripted reply.
#[derive(Debug, Clone)]
pub struct FakeResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    /// Body pieces, sent one by one (chunked encoding unless a `content-length` header is set).
    pub chunks: Vec<Vec<u8>>,
    /// Pause before each piece.
    pub chunk_delay: Duration,
    /// Cut the connection after the pieces, without ending the body properly.
    pub drop_early: bool,
}

impl FakeResponse {
    /// A whole JSON body at once.
    pub fn json(status: u16, body: &str) -> Self {
        Self {
            status,
            headers: vec![
                ("content-type".into(), "application/json".into()),
                ("content-length".into(), body.len().to_string()),
            ],
            chunks: vec![body.as_bytes().to_vec()],
            chunk_delay: Duration::ZERO,
            drop_early: false,
        }
    }

    /// A `200` event stream, one piece per event, each `(event name, data)`; an empty name
    /// writes no `event:` line.
    pub fn sse(events: &[(&str, &str)]) -> Self {
        let chunks = events
            .iter()
            .map(|(name, data)| {
                let mut text = String::new();
                if !name.is_empty() {
                    text.push_str(&format!("event: {name}\n"));
                }
                text.push_str(&format!("data: {data}\n\n"));
                text.into_bytes()
            })
            .collect();
        Self {
            status: 200,
            headers: vec![("content-type".into(), "text/event-stream".into())],
            chunks,
            chunk_delay: Duration::ZERO,
            drop_early: false,
        }
    }

    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.into(), value.into()));
        self
    }
}

/// A request as the server received it. Header names are lower-case.
#[derive(Debug, Clone)]
pub struct RecordedRequest {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: String,
}

impl RecordedRequest {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub struct FakeServer {
    addr: SocketAddr,
    requests: Arc<Mutex<Vec<RecordedRequest>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl FakeServer {
    /// Serves `responses` in order, one per connection. Once they run out, every further
    /// request gets a `418` so a test that asks too often fails loudly.
    pub fn start(responses: Vec<FakeResponse>) -> FakeServer {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind 127.0.0.1");
        let addr = listener.local_addr().expect("local addr");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let (log, halt) = (requests.clone(), stop.clone());
        let thread = thread::spawn(move || {
            let mut script = responses.into_iter();
            for conn in listener.incoming() {
                if halt.load(Ordering::SeqCst) {
                    break;
                }
                let Ok(stream) = conn else { continue };
                let response = script.next().unwrap_or_else(|| {
                    FakeResponse::json(418, "{\"error\":\"FakeServer: no scripted response left\"}")
                });
                serve(stream, &response, &log, &halt);
            }
        });
        FakeServer {
            addr,
            requests,
            stop,
            thread: Some(thread),
        }
    }

    /// `http://127.0.0.1:<port>`, without a trailing slash.
    pub fn base_url(&self) -> String {
        format!("http://{}", self.addr)
    }

    /// Everything received so far, in order.
    pub fn requests(&self) -> Vec<RecordedRequest> {
        self.requests.lock().unwrap().clone()
    }
}

impl Drop for FakeServer {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the accept loop so it sees the flag.
        let _ = TcpStream::connect(self.addr);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

fn serve(
    stream: TcpStream,
    response: &FakeResponse,
    log: &Mutex<Vec<RecordedRequest>>,
    halt: &AtomicBool,
) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
    let mut reader = BufReader::new(match stream.try_clone() {
        Ok(s) => s,
        Err(_) => return,
    });
    let Some(request) = read_request(&mut reader) else {
        return;
    };
    log.lock().unwrap().push(request);
    let _ = write_response(stream, response, halt);
}

fn read_request(reader: &mut BufReader<TcpStream>) -> Option<RecordedRequest> {
    let mut line = String::new();
    reader.read_line(&mut line).ok()?;
    let mut parts = line.split_whitespace();
    let method = parts.next()?.to_string();
    let path = parts.next()?.to_string();
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).ok()?;
        let line = line.trim_end();
        if line.is_empty() {
            break;
        }
        if let Some((k, v)) = line.split_once(':') {
            headers.push((k.trim().to_ascii_lowercase(), v.trim().to_string()));
        }
    }
    let find = |name: &str| {
        headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v): &(String, String)| v.clone())
    };
    let body = if find("transfer-encoding").is_some_and(|v| v.contains("chunked")) {
        read_chunked(reader)?
    } else {
        let len: usize = find("content-length")
            .and_then(|v| v.parse().ok())
            .unwrap_or(0);
        let mut body = vec![0; len];
        reader.read_exact(&mut body).ok()?;
        body
    };
    Some(RecordedRequest {
        method,
        path,
        headers,
        body: String::from_utf8_lossy(&body).into_owned(),
    })
}

fn read_chunked(reader: &mut BufReader<TcpStream>) -> Option<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut size = String::new();
        reader.read_line(&mut size).ok()?;
        let size = usize::from_str_radix(size.trim().split(';').next()?, 16).ok()?;
        let mut chunk = vec![0; size + 2];
        reader.read_exact(&mut chunk).ok()?;
        if size == 0 {
            return Some(body);
        }
        body.extend_from_slice(&chunk[..size]);
    }
}

fn write_response(
    mut stream: TcpStream,
    r: &FakeResponse,
    halt: &AtomicBool,
) -> std::io::Result<()> {
    let fixed_length = r
        .headers
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-length"));
    let mut head = format!("HTTP/1.1 {} Fake\r\nconnection: close\r\n", r.status);
    for (k, v) in &r.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    if !fixed_length {
        head.push_str("transfer-encoding: chunked\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes())?;
    stream.flush()?;
    for chunk in &r.chunks {
        if !pause(r.chunk_delay, halt) {
            // The server is being dropped: cut the connection instead of finishing.
            return stream.shutdown(Shutdown::Both);
        }
        if fixed_length {
            stream.write_all(chunk)?;
        } else if !chunk.is_empty() {
            stream.write_all(format!("{:x}\r\n", chunk.len()).as_bytes())?;
            stream.write_all(chunk)?;
            stream.write_all(b"\r\n")?;
        }
        stream.flush()?;
    }
    if r.drop_early {
        return stream.shutdown(Shutdown::Both);
    }
    if !fixed_length {
        stream.write_all(b"0\r\n\r\n")?;
    }
    stream.flush()
}

/// Sleeps in short slices; `false` when the server is shutting down.
fn pause(wait: Duration, halt: &AtomicBool) -> bool {
    let end = std::time::Instant::now() + wait;
    while std::time::Instant::now() < end {
        if halt.load(Ordering::SeqCst) {
            return false;
        }
        thread::sleep(Duration::from_millis(10).min(wait));
    }
    !halt.load(Ordering::SeqCst)
}

/// A scripted Claude Code or Codex: a real program in its own folder. `script` says what it
/// does for each use (`version`, `status`, `login`, `turn`, and `turn2` for the second reply
/// on); `testing/fake_program.rs` lists the words a script can use.
pub struct FakeProgram {
    dir: PathBuf,
}

impl FakeProgram {
    pub fn new(name: &str) -> Self {
        static BUILT: OnceLock<PathBuf> = OnceLock::new();
        let built = BUILT.get_or_init(build_fake_program);
        let dir = built.with_file_name(format!("{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fake program folder");
        let fake = Self { dir };
        // A link, not a copy: Linux refuses to run a file another thread's child still holds
        // open for writing.
        std::fs::hard_link(built, fake.exe()).expect("fake program");
        fake
    }

    pub fn exe(&self) -> PathBuf {
        self.dir
            .join(format!("program{}", std::env::consts::EXE_SUFFIX))
    }

    /// An empty folder for the program to run in.
    pub fn work_dir(&self) -> PathBuf {
        self.dir.join("work")
    }

    pub fn script(self, file: &str, text: &str) -> Self {
        std::fs::write(self.dir.join(format!("{file}.txt")), text).expect("script");
        self
    }

    /// What the program was given: arguments, files, input and the answers of the game's tools.
    pub fn log(&self) -> String {
        std::fs::read_to_string(self.dir.join("log.txt")).unwrap_or_default()
    }

    /// Waits until something the program started (script word `linger`) is running.
    pub fn wait_until_started(&self) {
        for _ in 0..3000 {
            if std::fs::metadata(self.dir.join("heartbeat.txt")).is_ok_and(|m| m.len() > 0) {
                return;
            }
            thread::sleep(Duration::from_millis(10));
        }
        panic!("it never started");
    }

    /// Whether something the program started (script word `linger`) is still running.
    pub fn left_something_running(&self) -> bool {
        let beats = || std::fs::metadata(self.dir.join("heartbeat.txt")).map_or(0, |m| m.len());
        let before = beats();
        assert!(before > 0, "it never started");
        thread::sleep(Duration::from_millis(300));
        beats() > before
    }
}

impl Drop for FakeProgram {
    fn drop(&mut self) {
        // Windows cannot delete the folder of something still running.
        let _ = std::fs::write(self.dir.join("over.txt"), "");
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// Compiled once per version of its source and kept in the temporary folder.
fn build_fake_program() -> PathBuf {
    let text = include_str!("testing/fake_program.rs");
    let version = text.bytes().fold(0u32, |sum, b| {
        sum.wrapping_mul(31).wrapping_add(u32::from(b))
    });
    let dir = std::env::temp_dir().join(format!("orbit-fake-program-{version:08x}"));
    let suffix = std::env::consts::EXE_SUFFIX;
    let exe = dir.join(format!("fake{suffix}"));
    if exe.is_file() {
        return exe;
    }
    std::fs::create_dir_all(&dir).expect("fake program folder");
    // Test programs may build it at the same time: each its own file, then an atomic rename.
    let mine = dir.join(format!("build-{}", std::process::id()));
    let source = mine.with_extension("rs");
    let made = mine.with_extension("bin");
    std::fs::write(&source, text).expect("fake program source");
    let rustc = std::env::var_os("CARGO")
        .map(|cargo| Path::new(&cargo).with_file_name(format!("rustc{suffix}")))
        .filter(|rustc| rustc.is_file())
        .unwrap_or_else(|| "rustc".into());
    let built = std::process::Command::new(rustc)
        .args(["--edition", "2021", "-C", "strip=symbols", "--crate-name"])
        .args(["fake_program", "-o"])
        .arg(&made)
        .arg(&source)
        .output()
        .expect("rustc");
    assert!(
        built.status.success(),
        "{}",
        String::from_utf8_lossy(&built.stderr)
    );
    let _ = std::fs::remove_file(&source);
    if std::fs::rename(&made, &exe).is_err() {
        assert!(exe.is_file(), "could not keep the fake program");
        let _ = std::fs::remove_file(&made);
    }
    exe
}
