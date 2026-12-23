//! Not a module: `testing::FakeProgram` compiles this file and tests run it in place of Claude
//! Code or Codex. It plays the script next to it, chosen by its arguments, and writes what it
//! was given to `log.txt`.

use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf();
    if args.first().map(String::as_str) == Some("--linger") {
        // Something the program started: its heartbeat shows whether it is still there.
        // It ends with its test, or after a minute if the test could not say so.
        for _ in 0..3000 {
            if !dir.exists() || dir.join("over.txt").exists() {
                return;
            }
            append(&dir, "heartbeat.txt", ".");
            std::thread::sleep(Duration::from_millis(20));
        }
        return;
    }
    let has = |word: &str| args.iter().any(|a| a == word);
    let script = if has("--version") {
        "version.txt"
    } else if has("status") && has("--restricted") && dir.join("restricted.txt").exists() {
        "restricted.txt"
    } else if has("status") {
        "status.txt"
    } else if has("login") {
        "login.txt"
    } else {
        append(&dir, "log.txt", &format!("args: {}\n", args.join("|")));
        for name in ["CLAUDE_CODE_DISABLE_ADVISOR_TOOL", "ENABLE_TOOL_SEARCH"] {
            let value = std::env::var(name).unwrap_or_default();
            append(&dir, "log.txt", &format!("env: {name}={value}\n"));
        }
        // A second run plays its own script, if there is one.
        let runs = std::fs::read_to_string(dir.join("log.txt")).unwrap();
        if runs.matches("args: ").count() > 1 && dir.join("turn2.txt").exists() {
            "turn2.txt"
        } else {
            "turn.txt"
        }
    };
    let script = std::fs::read_to_string(dir.join(script)).unwrap_or_default();
    let config = args
        .iter()
        .position(|a| a == "--mcp-config")
        .map(|i| std::fs::read_to_string(&args[i + 1]).unwrap());
    if let Some(i) = args.iter().position(|a| a == "--system-prompt-file") {
        let system = std::fs::read_to_string(&args[i + 1]).unwrap();
        append(&dir, "log.txt", &format!("system: {system}\n"));
    }
    if let Some(config) = &config {
        append(&dir, "log.txt", &format!("config: {config}\n"));
    }
    for line in script.lines() {
        let (word, rest) = line.split_once(' ').unwrap_or((line, ""));
        match word {
            "out" => {
                // A test may stop the program while it writes.
                if writeln!(std::io::stdout(), "{rest}").is_err() {
                    return;
                }
                let _ = std::io::stdout().flush();
            }
            "err" => eprintln!("{rest}"),
            "sleep" => std::thread::sleep(Duration::from_millis(rest.parse().unwrap())),
            "exit" => std::process::exit(rest.parse().unwrap()),
            "stdin" => {
                let mut text = String::new();
                std::io::stdin().read_to_string(&mut text).unwrap();
                append(&dir, "log.txt", &format!("stdin: {text}\n"));
            }
            "wait" => loop {
                let mut line = String::new();
                if std::io::stdin().lock().read_line(&mut line).unwrap_or(0) == 0 {
                    return;
                }
                append(&dir, "log.txt", &format!("got: {line}"));
                if line.contains(rest) {
                    break;
                }
            },
            // `rpc ok|<token> <json>`: a message to the MCP server in --mcp-config.
            "rpc" => {
                let (token, body) = rest.split_once(' ').unwrap();
                let config = config.as_deref().unwrap();
                let url = config.split("http://").nth(1).unwrap();
                let address = url.split('/').next().unwrap();
                let token = match token {
                    "ok" => std::env::var("ORBIT_ENGINE_BRIDGE_TOKEN").unwrap(),
                    other => other.to_string(),
                };
                let answer = post(address, &token, body);
                append(&dir, "log.txt", &format!("rpc: {answer}\n"));
            }
            "linger" => {
                std::process::Command::new(std::env::current_exe().unwrap())
                    .arg("--linger")
                    .spawn()
                    .unwrap();
            }
            "" => {}
            other => panic!("unknown word in the script: {other}"),
        }
    }
}

fn post(address: &str, token: &str, body: &str) -> String {
    let mut stream = TcpStream::connect(address).unwrap();
    write!(
        stream,
        "POST /mcp HTTP/1.1\r\nhost: {address}\r\nauthorization: Bearer {token}\r\n\
         content-length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut answer = String::new();
    let _ = stream.read_to_string(&mut answer);
    answer.replace("\r\n", " ")
}

fn append(dir: &PathBuf, name: &str, text: &str) {
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(name))
        .unwrap();
    file.write_all(text.as_bytes()).unwrap();
}
