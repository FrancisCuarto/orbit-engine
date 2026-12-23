//! The MCP messages every Orbit Engine server answers the same way. `motor-cli mcp` carries them
//! over stdio and works on files; Studio carries them over local HTTP and works on the open scene.

use serde_json::{json, Value};

use crate::{base64_encode, ToolDef};

/// MCP protocol revisions the servers speak, newest first.
pub const SUPPORTED_PROTOCOL_VERSIONS: &[&str] =
    &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

/// Runs one tool: its content blocks, or what went wrong.
pub type CallTool<'a> = dyn FnMut(&str, &Value) -> Result<Vec<Value>, String> + 'a;

/// Answers one JSON-RPC message; `None` for notifications, which get no answer. `call` runs a
/// tool and returns its content blocks, or an error the model can read.
pub fn respond(request: &Value, tools: &[ToolDef], call: &mut CallTool<'_>) -> Option<Value> {
    let Some(method) = request["method"].as_str() else {
        return Some(error(Value::Null, -32600, "invalid request: no method"));
    };
    let id = request.get("id").filter(|id| !id.is_null())?.clone();
    if method == "notifications/initialized" {
        return None;
    }
    let params = &request["params"];
    let result = match method {
        "initialize" => json!({
            "protocolVersion": negotiate_protocol(params),
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "orbit-engine", "version": env!("CARGO_PKG_VERSION") }
        }),
        "ping" => json!({}),
        "tools/list" => {
            json!({ "tools": tools.iter().map(ToolDef::to_mcp_json).collect::<Vec<_>>() })
        }
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(error(id, -32602, "missing tool 'name'"));
            };
            match call(name, &params["arguments"]) {
                Ok(content) => json!({ "content": content }),
                Err(text) => json!({ "content": [text_block(&text)], "isError": true }),
            }
        }
        other => return Some(error(id, -32601, &format!("method not found: {other}"))),
    };
    Some(json!({ "jsonrpc": "2.0", "id": id, "result": result }))
}

/// A JSON-RPC error answer.
pub fn error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

pub fn text_block(text: &str) -> Value {
    json!({ "type": "text", "text": text })
}

pub fn image_block(png: &[u8]) -> Value {
    json!({ "type": "image", "data": base64_encode(png), "mimeType": "image/png" })
}

/// Picks the client's requested protocol revision if supported, else our newest.
fn negotiate_protocol(params: &Value) -> &'static str {
    let requested = params["protocolVersion"].as_str();
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == requested)
        .unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_negotiation_echoes_supported_or_falls_back() {
        assert_eq!(
            negotiate_protocol(&json!({"protocolVersion": "2024-11-05"})),
            "2024-11-05"
        );
        assert_eq!(
            negotiate_protocol(&json!({"protocolVersion": "1999-01-01"})),
            SUPPORTED_PROTOCOL_VERSIONS[0]
        );
    }
}
