//! The open game as an MCP server on this computer only, for the length of one reply.
//!
//! Claude Code reaches Studio's live scene through it, unsaved changes included. It listens on
//! 127.0.0.1, on a port the system picks, and answers only whoever has this reply's random
//! token, which travels in the program's environment (never in its arguments or in a file).

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use motor_tools::mcp::{self, image_block, text_block};
use motor_tools::ToolDef;
use serde_json::Value;

use super::Input;

const MAX_HEAD: u64 = 64 * 1024;
const MAX_BODY: usize = 8 * 1024 * 1024;

pub struct Bridge {
    addr: SocketAddr,
    token: String,
    stop: Arc<AtomicBool>,
}

struct Shared {
    token: String,
    tools: Vec<ToolDef>,
    tx: Sender<Input>,
}

impl Bridge {
    /// Tool calls arrive at `tx` as [`Input::Call`], one at a time from each connection.
    pub fn start(tools: Vec<ToolDef>, tx: Sender<Input>) -> std::io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let token = random_token()?;
        let stop = Arc::new(AtomicBool::new(false));
        let halt = stop.clone();
        let shared = Arc::new(Shared {
            token: token.clone(),
            tools,
            tx,
        });
        thread::Builder::new()
            .name("orbit-engine-bridge".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if halt.load(Ordering::SeqCst) {
                        break;
                    }
                    let (Ok(stream), shared) = (stream, shared.clone()) else {
                        continue;
                    };
                    let _ = thread::Builder::new()
                        .name("orbit-engine-bridge-call".into())
                        .spawn(move || serve(stream, &shared));
                }
            })?;
        Ok(Self { addr, token, stop })
    }

    pub fn url(&self) -> String {
        format!("http://{}/mcp", self.addr)
    }

    pub fn token(&self) -> &str {
        &self.token
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the accept loop so it sees the flag.
        let _ = TcpStream::connect(self.addr);
    }
}

/// 256 random bits from the operating system.
fn random_token() -> std::io::Result<String> {
    let mut bytes = [0u8; 32];
    crate::http::crypto_provider()
        .secure_random
        .fill(&mut bytes)
        .map_err(|_| std::io::Error::other("no secure random numbers"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn serve(mut stream: TcpStream, shared: &Shared) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let (status, body) = match stream.try_clone().ok().and_then(|s| read(s, &shared.token)) {
        None => ("400 Bad Request", None),
        Some(Err(status)) => (status, None),
        Some(Ok(request)) => match answer(&request, shared) {
            Some(response) => ("200 OK", Some(response.to_string())),
            None => ("202 Accepted", None),
        },
    };
    let body = body.unwrap_or_default();
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\
         connection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.flush();
}

/// The JSON of one authorised POST; `Err` is the HTTP status to refuse with.
fn read(stream: TcpStream, token: &str) -> Option<Result<Value, &'static str>> {
    let mut head = BufReader::new(stream).take(MAX_HEAD);
    let mut line = String::new();
    head.read_line(&mut line).ok()?;
    let post = line.starts_with("POST ");
    let (mut length, mut allowed) = (0usize, false);
    loop {
        line.clear();
        if head.read_line(&mut line).ok()? == 0 {
            return None;
        }
        let Some((name, value)) = line.trim_end().split_once(':') else {
            break;
        };
        match name.to_ascii_lowercase().as_str() {
            "authorization" => {
                allowed = value
                    .trim()
                    .strip_prefix("Bearer ")
                    .is_some_and(|t| same(t, token));
            }
            "content-length" => length = value.trim().parse().ok()?,
            _ => {}
        }
    }
    if !allowed {
        return Some(Err("401 Unauthorized"));
    }
    if !post {
        return Some(Err("405 Method Not Allowed"));
    }
    if length > MAX_BODY {
        return Some(Err("413 Content Too Large"));
    }
    let mut body = vec![0; length];
    // Anything after the head limit was already checked against its own.
    head.set_limit(length as u64);
    head.read_exact(&mut body).ok()?;
    Some(serde_json::from_slice(&body).map_err(|_| "400 Bad Request"))
}

/// Compares without telling, through its timing, how much of the token was right.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0, |acc, (x, y)| acc | (x ^ y))
            == 0
}

fn answer(request: &Value, shared: &Shared) -> Option<Value> {
    mcp::respond(request, &shared.tools, &mut |name, args| {
        let gone = || "the reply was stopped".to_string();
        let (reply, outcome) = mpsc::channel();
        let call = Input::Call {
            name: name.to_string(),
            input: args.clone(),
            reply,
        };
        shared.tx.send(call).map_err(|_| gone())?;
        let outcome = outcome.recv().map_err(|_| gone())?;
        if outcome.is_error {
            return Err(outcome.text);
        }
        let image = outcome.image_png.as_deref().map(image_block);
        Ok(std::iter::once(text_block(&outcome.text))
            .chain(image)
            .collect())
    })
}
