//! Server-sent events, read incrementally from a byte stream.

use std::io::{self, Read};

/// One dispatched event: its `event:` name (if any) and its `data:` lines joined by `\n`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SseEvent {
    pub event: Option<String>,
    pub data: String,
}

/// Reads [`SseEvent`]s from any byte stream.
///
/// Raw bytes are buffered and decoded only once a whole line has arrived, so a character split
/// across two network reads (an accent, an emoji) decodes intact. An event that the stream cuts
/// off before its closing blank line is dropped, as the SSE standard says.
pub struct SseReader<R: Read> {
    inner: R,
    buf: Vec<u8>,
    event: Option<String>,
    data: Vec<String>,
    eof: bool,
    first_line: bool,
}

impl<R: Read> SseReader<R> {
    pub fn new(inner: R) -> Self {
        Self {
            inner,
            buf: Vec::new(),
            event: None,
            data: Vec::new(),
            eof: false,
            first_line: true,
        }
    }

    /// Takes the next complete line out of the buffer, without its line ending.
    fn take_line(&mut self) -> Option<Vec<u8>> {
        let pos = self.buf.iter().position(|&b| b == b'\n')?;
        let mut line: Vec<u8> = self.buf.drain(..=pos).collect();
        line.pop();
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        Some(line)
    }

    /// Applies one line; returns an event when the line is the blank one that ends it.
    fn process_line(&mut self, line: &str) -> Option<SseEvent> {
        let line = if self.first_line {
            self.first_line = false;
            line.strip_prefix('\u{feff}').unwrap_or(line)
        } else {
            line
        };
        if line.is_empty() {
            let event = self.event.take();
            if self.data.is_empty() {
                return None;
            }
            let data = std::mem::take(&mut self.data).join("\n");
            return Some(SseEvent { event, data });
        }
        if line.starts_with(':') {
            return None;
        }
        let (field, value) = match line.split_once(':') {
            Some((f, v)) => (f, v.strip_prefix(' ').unwrap_or(v)),
            None => (line, ""),
        };
        match field {
            "event" => self.event = Some(value.to_string()),
            "data" => self.data.push(value.to_string()),
            _ => {}
        }
        None
    }
}

impl<R: Read> Iterator for SseReader<R> {
    type Item = io::Result<SseEvent>;

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(line) = self.take_line() {
                let line = match String::from_utf8(line) {
                    Ok(line) => line,
                    Err(e) => return Some(Err(io::Error::new(io::ErrorKind::InvalidData, e))),
                };
                if let Some(event) = self.process_line(&line) {
                    return Some(Ok(event));
                }
                continue;
            }
            if self.eof {
                return None;
            }
            let mut chunk = [0u8; 8192];
            match self.inner.read(&mut chunk) {
                Ok(0) => self.eof = true,
                Ok(n) => self.buf.extend_from_slice(&chunk[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(e) => return Some(Err(e)),
            }
        }
    }
}
