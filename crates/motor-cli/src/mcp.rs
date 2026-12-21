use std::fs;
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};

use motor_core::feedback::{assets_dir, feedback_dir};
use motor_core::project::{scene_name_for, DirSource, SceneSource};
use motor_core::{inspect_world_summary, read_scene_file, write_scene_file, World};
use motor_render::{Camera, MotorRenderer};
use motor_tools::{base64_encode, require_str, tool_defs, ToolSet};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// MCP protocol revisions this server speaks, newest first.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] =
    &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const DEFAULT_WIDTH: u32 = 800;
const DEFAULT_HEIGHT: u32 = 600;

#[derive(Debug, Deserialize)]
struct JsonRpcRequest {
    #[allow(dead_code)]
    jsonrpc: Option<String>,
    id: Option<Value>,
    method: String,
    #[serde(default)]
    params: Value,
}

#[derive(Debug, Serialize)]
struct JsonRpcResponse {
    jsonrpc: &'static str,
    id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<JsonRpcError>,
}

#[derive(Debug, Serialize)]
struct JsonRpcError {
    code: i64,
    message: String,
}

impl JsonRpcResponse {
    fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: Some(result),
            error: None,
        }
    }

    fn err(id: Value, code: i64, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0",
            id,
            result: None,
            error: Some(JsonRpcError {
                code,
                message: message.into(),
            }),
        }
    }
}

/// Stateful stdio MCP server holding the active `World` and lazily initialized `MotorRenderer`.
pub struct McpServer {
    world: World,
    renderer: Option<MotorRenderer>,
    /// Last scene file loaded/saved; feedback files are looked up next to it.
    scene_path: Option<PathBuf>,
    /// The scene's folder, where `goto` finds the other scenes of the game.
    folder: Option<DirSource>,
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            world: World::new(),
            renderer: None,
            scene_path: None,
            folder: None,
        }
    }

    /// Runs the line-delimited JSON-RPC 2.0 loop over `stdin` and `stdout`.
    pub fn run_stdio(&mut self) -> io::Result<()> {
        let stdin = io::stdin();
        let stdout = io::stdout();
        let reader = io::BufReader::new(stdin.lock());
        let mut writer = stdout.lock();

        for line_res in reader.lines() {
            let line = line_res?;
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }

            if let Some(response) = self.handle_line(trimmed) {
                let encoded = serde_json::to_string(&response).map_err(io::Error::other)?;
                writeln!(writer, "{encoded}")?;
                writer.flush()?;
            }
        }

        Ok(())
    }

    /// Processes a single JSON-RPC request line and returns an optional response.
    fn handle_line(&mut self, line: &str) -> Option<JsonRpcResponse> {
        let req: JsonRpcRequest = match serde_json::from_str(line) {
            Ok(r) => r,
            Err(e) => {
                return Some(JsonRpcResponse::err(
                    Value::Null,
                    -32700,
                    format!("parse error: {e}"),
                ));
            }
        };

        // Notifications (no id, or explicitly notifications/initialized) do not receive a response.
        if req.method == "notifications/initialized" || req.id.is_none() {
            return None;
        }

        let id = req.id.unwrap_or(Value::Null);
        let resp = match req.method.as_str() {
            "initialize" => JsonRpcResponse::ok(
                id,
                json!({
                    "protocolVersion": negotiate_protocol(&req.params),
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "orbit-engine",
                        "version": env!("CARGO_PKG_VERSION")
                    }
                }),
            ),
            "ping" => JsonRpcResponse::ok(id, json!({})),
            "tools/list" => JsonRpcResponse::ok(id, json!({ "tools": tool_definitions() })),
            "tools/call" => self.handle_tool_call(id, &req.params),
            other => JsonRpcResponse::err(id, -32601, format!("method not found: {other}")),
        };

        Some(resp)
    }

    fn handle_tool_call(&mut self, id: Value, params: &Value) -> JsonRpcResponse {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return JsonRpcResponse::err(id, -32602, "missing tool 'name'");
        };
        let args = params.get("arguments").unwrap_or(&Value::Null);

        let result = match name {
            "load_scene" => self.tool_load_scene(args).map(text_content),
            "save_scene" => self.tool_save_scene(args).map(text_content),
            "get_dsl_slice" => self.tool_get_dsl_slice(args).map(text_content),
            "apply_patch" => self.tool_apply_patch(args).map(text_content),
            "simulate" => self.tool_simulate(args).map(text_content),
            "probe_spatial" => Ok(text_content(motor_tools::probe(&self.world))),
            "get_entity" => self.tool_get_entity(args).map(text_content),
            "get_feedback" => self.tool_get_feedback(args).map(text_content),
            "capture_frame" => self.tool_capture_frame(args),
            "list_assets" => Ok(text_content(self.tool_list_assets(args))),
            "make_model" => self.tool_make_model(args),
            unknown => Err(format!("unknown tool: {unknown}")),
        };

        match result {
            Ok(content) => JsonRpcResponse::ok(id, json!({ "content": content })),
            Err(err_text) => JsonRpcResponse::ok(
                id,
                json!({ "content": text_content(err_text), "isError": true }),
            ),
        }
    }

    fn tool_load_scene(&mut self, args: &Value) -> Result<String, String> {
        let path = require_str(args, "path")?;
        let world = read_scene_file(Path::new(path)).map_err(|e| format!("load error: {e}"))?;
        self.world = world;
        let project = self.set_scene_path(path);
        Ok(match project {
            Some(line) => format!("{}\n{line}", inspect_world_summary(&self.world)),
            None => inspect_world_summary(&self.world),
        })
    }

    /// Remembers the scene file and its folder; returns the project line for the reply.
    fn set_scene_path(&mut self, path: &str) -> Option<String> {
        let path = PathBuf::from(path);
        let folder = DirSource::for_scene(&path);
        self.scene_path = Some(path);
        match folder {
            Ok(folder) => {
                let line = motor_tools::project_info(&folder);
                self.folder = Some(folder);
                line
            }
            Err(e) => {
                self.folder = None;
                Some(format!("project error: {e}"))
            }
        }
    }

    fn tool_save_scene(&mut self, args: &Value) -> Result<String, String> {
        let path = require_str(args, "path")?;
        write_scene_file(Path::new(path), &self.world).map_err(|e| format!("save error: {e}"))?;
        self.set_scene_path(path);
        let also = match &self.world.library {
            Some(lib) => format!(" and {}", lib.file),
            None => String::new(),
        };
        Ok(format!(
            "ok: saved {} entities{also}",
            self.world.entities.len()
        ))
    }

    fn tool_get_dsl_slice(&self, args: &Value) -> Result<String, String> {
        Ok(motor_tools::get_dsl_slice(&self.world, args))
    }

    fn tool_apply_patch(&mut self, args: &Value) -> Result<String, String> {
        motor_tools::apply_patch(&mut self.world, args)
    }

    fn tool_simulate(&mut self, args: &Value) -> Result<String, String> {
        let folder = self.folder.as_ref().map(|f| f as &dyn SceneSource);
        let scene = self.scene_path.as_deref().and_then(scene_name_for);
        motor_tools::simulate(&self.world, args, folder, scene.as_deref()).map(|report| report.text)
    }

    fn tool_get_entity(&self, args: &Value) -> Result<String, String> {
        motor_tools::get_entity(&self.world, args)
    }

    fn tool_list_assets(&self, args: &Value) -> String {
        let dir = match args.get("dir").and_then(Value::as_str) {
            Some(d) => PathBuf::from(d),
            None => assets_dir(self.scene_path.as_deref()),
        };
        motor_tools::list_assets(&dir)
    }

    fn tool_make_model(&self, args: &Value) -> Result<Vec<Value>, String> {
        if self.scene_path.is_none() {
            return Err(
                "no scene file yet: call load_scene or save_scene first (models go to the \
                 scene's assets/ folder)"
                    .to_string(),
            );
        }
        let dir = assets_dir(self.scene_path.as_deref());
        let made = motor_tools::make_model(&dir, args, motor_tools::find_sculta().as_deref())?;
        let mut content = Vec::new();
        if let Some(png) = &made.preview_png {
            content.push(
                json!({ "type": "image", "data": base64_encode(png), "mimeType": "image/png" }),
            );
        }
        content.push(json!({ "type": "text", "text": made.text }));
        Ok(content)
    }

    fn tool_get_feedback(&self, args: &Value) -> Result<String, String> {
        let dir = match args.get("dir").and_then(Value::as_str) {
            Some(d) => PathBuf::from(d),
            None => feedback_dir(self.scene_path.as_deref()),
        };
        let clear = args.get("clear").and_then(Value::as_bool).unwrap_or(false);
        motor_tools::read_feedback(&dir, clear)
    }

    fn tool_capture_frame(&mut self, args: &Value) -> Result<Vec<Value>, String> {
        let width = args
            .get("width")
            .and_then(Value::as_u64)
            .map(|v| u32::try_from(v).map_err(|_| format!("invalid width: {v}")))
            .transpose()?
            .unwrap_or(DEFAULT_WIDTH);
        let height = args
            .get("height")
            .and_then(Value::as_u64)
            .map(|v| u32::try_from(v).map_err(|_| format!("invalid height: {v}")))
            .transpose()?
            .unwrap_or(DEFAULT_HEIGHT);
        let out_path = args.get("out_path").and_then(Value::as_str);

        if self.renderer.is_none() {
            let renderer =
                MotorRenderer::new_headless().map_err(|e| format!("renderer init error: {e}"))?;
            self.renderer = Some(renderer);
        }
        let renderer = self
            .renderer
            .as_mut()
            .expect("renderer initialized just above");

        renderer.set_assets_dir(Some(assets_dir(self.scene_path.as_deref())));
        renderer.refresh_assets();
        let camera = Camera::for_mode(self.world.config.mode);
        let png_bytes = renderer
            .render_offscreen_png(&self.world, &camera, width, height)
            .map_err(|e| format!("render error: {e}"))?;

        let mut note = format!("ok: rendered {width}x{height} ({} bytes)", png_bytes.len());
        let missing = renderer.missing_assets();
        if !missing.is_empty() {
            note.push_str(&format!("; missing assets: {}", missing.join(", ")));
        }
        if let Some(path) = out_path {
            fs::write(path, &png_bytes).map_err(|e| format!("io error writing '{path}': {e}"))?;
            note.push_str(&format!(" -> {path}"));
        }

        Ok(vec![
            json!({ "type": "image", "data": base64_encode(&png_bytes), "mimeType": "image/png" }),
            json!({ "type": "text", "text": note }),
        ])
    }
}

impl Default for McpServer {
    fn default() -> Self {
        Self::new()
    }
}

/// Picks the client's requested protocol revision if supported, else our newest.
fn negotiate_protocol(params: &Value) -> &'static str {
    let requested = params.get("protocolVersion").and_then(Value::as_str);
    SUPPORTED_PROTOCOL_VERSIONS
        .iter()
        .copied()
        .find(|v| Some(*v) == requested)
        .unwrap_or(SUPPORTED_PROTOCOL_VERSIONS[0])
}

fn text_content(text: String) -> Vec<Value> {
    vec![json!({ "type": "text", "text": text })]
}

fn tool_definitions() -> Value {
    Value::Array(
        tool_defs(ToolSet::Mcp)
            .iter()
            .map(|def| def.to_mcp_json())
            .collect(),
    )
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
