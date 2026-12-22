use std::io::{self, Read};
use std::time::Duration;

use motor_agent::testing::{FakeResponse, FakeServer};
use motor_agent::{
    check_url, http_agent, is_local_url, retry_delay, AgentError, ErrorKind, Lang, RetryPolicy,
    SseEvent, SseReader,
};

/// Hands out its bytes one at a time, like a slow network.
struct OneByteAtATime {
    bytes: Vec<u8>,
    pos: usize,
}

impl Read for OneByteAtATime {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pos >= self.bytes.len() || buf.is_empty() {
            return Ok(0);
        }
        buf[0] = self.bytes[self.pos];
        self.pos += 1;
        Ok(1)
    }
}

fn events(stream: &str) -> Vec<SseEvent> {
    SseReader::new(stream.as_bytes())
        .collect::<io::Result<Vec<_>>>()
        .unwrap()
}

#[test]
fn sse_parses_events_split_across_reads() {
    let stream = "event: a\ndata: ¡Acción! 🎮\n\n";
    let reader = OneByteAtATime {
        bytes: stream.as_bytes().to_vec(),
        pos: 0,
    };
    let got: Vec<SseEvent> = SseReader::new(reader)
        .collect::<io::Result<Vec<_>>>()
        .unwrap();
    assert_eq!(
        got,
        vec![SseEvent {
            event: Some("a".into()),
            data: "¡Acción! 🎮".into(),
        }]
    );
}

#[test]
fn sse_handles_crlf_comments_and_multiline_data() {
    let got = events(
        ": keep-alive\r\n\r\nevent: delta\r\ndata: one\r\ndata:two\r\nid: 7\r\n\r\ndata: [DONE]\n\n\
         data: cut off without a blank line",
    );
    assert_eq!(
        got,
        vec![
            SseEvent {
                event: Some("delta".into()),
                data: "one\ntwo".into(),
            },
            SseEvent {
                event: None,
                data: "[DONE]".into(),
            },
        ]
    );
}

#[test]
fn error_messages_name_the_provider_in_both_languages() {
    let key = AgentError::new(ErrorKind::InvalidKey, "Claude", "401");
    assert_eq!(
        key.user_message(Lang::Es),
        "La clave no funciona. Revísala en Agentes."
    );

    let credit = AgentError::new(ErrorKind::NoCredit, "ChatGPT", "402");
    assert_eq!(
        credit.user_message(Lang::Es),
        "Tu cuenta de ChatGPT no tiene saldo. Recárgala en su página y vuelve a intentarlo."
    );

    let offline = AgentError::new(ErrorKind::Network, "Ollama", "refused").with_local(true);
    assert_eq!(
        offline.user_message(Lang::Es),
        "No hay conexión con Ollama. ¿Está abierto Ollama?"
    );
    let online = AgentError::new(ErrorKind::Network, "Gemini", "timeout");
    assert_eq!(
        online.user_message(Lang::Es),
        "No hay conexión con Gemini. Revisa internet."
    );
    assert_eq!(
        online.user_message(Lang::En),
        "No connection to Gemini. Check your internet."
    );
    assert!(online.is_retryable());
    assert!(!key.is_retryable());
}

#[test]
fn redact_removes_the_key_from_details() {
    let err = AgentError::new(
        ErrorKind::InvalidKey,
        "Claude",
        "invalid x-api-key: sk-ant-secret-123 (sk-ant-secret-123)",
    )
    .redact("sk-ant-secret-123");
    assert!(!err.details().contains("sk-ant-secret-123"));
    assert!(!format!("{err} {err:?}").contains("sk-ant-secret-123"));
    // An empty key must not mangle the details.
    let err = AgentError::new(ErrorKind::Other, "Claude", "boom").redact("");
    assert_eq!(err.details(), "boom");
}

#[test]
fn retry_delay_doubles_caps_and_honours_retry_after() {
    let p = RetryPolicy::default();
    assert_eq!(p.max_retries, 4);
    let secs: Vec<u64> = (0..6).map(|a| retry_delay(&p, a, None).as_secs()).collect();
    assert_eq!(secs, vec![2, 4, 8, 16, 30, 30]);
    assert_eq!(
        retry_delay(&p, 0, Some(Duration::from_secs(45))),
        Duration::from_secs(45)
    );
    assert_eq!(
        retry_delay(&p, 0, Some(Duration::from_secs(600))),
        Duration::from_secs(60)
    );
    // Huge attempt numbers must not overflow.
    assert_eq!(retry_delay(&p, 200, None), Duration::from_secs(30));
}

#[test]
fn urls_need_https_unless_local() {
    for ok in [
        "http://localhost:11434/v1",
        "http://192.168.1.5:1234/v1",
        "http://10.0.0.2",
        "http://127.0.0.1:8080/v1",
        "http://[::1]:11434/v1",
        "http://172.20.1.1/v1",
        "https://api.anthropic.com",
        "HTTPS://api.openai.com/v1",
    ] {
        assert!(check_url(ok, "X").is_ok(), "{ok} should be allowed");
    }
    for bad in [
        "http://example.com",
        "http://172.32.0.1/v1",
        "http://localhost.example.com",
        "http://user@example.com",
        "ftp://localhost",
        "",
    ] {
        assert!(check_url(bad, "X").is_err(), "{bad} should be refused");
    }
    assert!(is_local_url("http://localhost:1234"));
    assert!(!is_local_url("https://api.openai.com/v1"));
}

#[test]
fn http_agent_streams_a_body_from_the_fake_server() {
    let server = FakeServer::start(vec![FakeResponse {
        status: 200,
        headers: vec![("content-type".into(), "text/event-stream".into())],
        chunks: vec![
            b"data: uno\n\n".to_vec(),
            b"data: dos\n\n".to_vec(),
            b"data: tres\n\n".to_vec(),
        ],
        chunk_delay: Duration::from_millis(30),
        drop_early: false,
    }]);
    let mut resp = http_agent()
        .post(format!("{}/v1/messages", server.base_url()))
        .header("x-test", "1")
        .send("{\"hola\":true}")
        .unwrap();
    assert_eq!(resp.status().as_u16(), 200);
    let reader = resp.body_mut().as_reader();
    let data: Vec<String> = SseReader::new(reader).map(|e| e.unwrap().data).collect();
    assert_eq!(data, vec!["uno", "dos", "tres"]);

    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].method, "POST");
    assert_eq!(requests[0].path, "/v1/messages");
    assert_eq!(requests[0].body, "{\"hola\":true}");
    assert!(requests[0]
        .headers
        .iter()
        .any(|(k, v)| k == "x-test" && v == "1"));
}

#[test]
fn http_agent_returns_error_statuses_instead_of_failing() {
    let server = FakeServer::start(vec![FakeResponse::json(
        529,
        r#"{"type":"error","error":{"type":"overloaded_error"}}"#,
    )]);
    let mut resp = http_agent()
        .post(format!("{}/v1/messages", server.base_url()))
        .send("{}")
        .unwrap();
    assert_eq!(resp.status().as_u16(), 529);
    let body = resp.body_mut().read_to_string().unwrap();
    assert!(body.contains("overloaded_error"));
}
