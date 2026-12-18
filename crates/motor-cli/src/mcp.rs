use std::collections::BTreeMap;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

use motor_core::assets::list_png_assets;
use motor_core::feedback::{assets_dir, feedback_dir, INTENT_IR_FILE, PIN_FEEDBACK_FILE};
use motor_core::{
    apply_patch, get_entity_state, inspect_world_summary, parse_dsl, probe_spatial, serialize_dsl,
    serialize_dsl_filtered, simulate_with_inputs, status_str, InputScript, SimEvent, World,
};
use motor_render::{Camera, MotorRenderer};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// MCP protocol revisions this server speaks, newest first.
const SUPPORTED_PROTOCOL_VERSIONS: &[&str] =
    &["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];
const DEFAULT_DT: f32 = 1.0 / 60.0;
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
}

impl McpServer {
    pub fn new() -> Self {
        Self {
            world: World::new(),
            renderer: None,
            scene_path: None,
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
                        "name": "aifengine",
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
            "probe_spatial" => Ok(text_content(probe_spatial(&self.world))),
            "get_entity" => self.tool_get_entity(args).map(text_content),
            "get_feedback" => self.tool_get_feedback(args).map(text_content),
            "capture_frame" => self.tool_capture_frame(args),
            "list_assets" => Ok(text_content(self.tool_list_assets(args))),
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
        let dsl =
            fs::read_to_string(path).map_err(|e| format!("io error reading '{path}': {e}"))?;
        let world = parse_dsl(&dsl).map_err(|e| format!("dsl parse error: {e}"))?;
        self.world = world;
        self.scene_path = Some(PathBuf::from(path));
        Ok(inspect_world_summary(&self.world))
    }

    fn tool_save_scene(&mut self, args: &Value) -> Result<String, String> {
        let path = require_str(args, "path")?;
        let dsl = serialize_dsl(&self.world);
        fs::write(path, dsl).map_err(|e| format!("io error writing '{path}': {e}"))?;
        self.scene_path = Some(PathBuf::from(path));
        Ok(format!("ok: saved {} entities", self.world.entities.len()))
    }

    fn tool_get_dsl_slice(&self, args: &Value) -> Result<String, String> {
        let filter = args.get("filter").and_then(Value::as_str);
        Ok(serialize_dsl_filtered(&self.world, filter))
    }

    fn tool_apply_patch(&mut self, args: &Value) -> Result<String, String> {
        let patch_str = require_str(args, "patch_str")?;
        apply_patch(&mut self.world, patch_str).map_err(|e| format!("patch error: {e}"))
    }

    fn tool_simulate(&mut self, args: &Value) -> Result<String, String> {
        let ticks_u64 = args
            .get("ticks")
            .and_then(Value::as_u64)
            .ok_or_else(|| "missing or invalid integer 'ticks'".to_string())?;
        let ticks = u32::try_from(ticks_u64)
            .map_err(|_| format!("'ticks' out of range for u32: {ticks_u64}"))?;
        let dt = args
            .get("dt")
            .and_then(Value::as_f64)
            .map(|v| v as f32)
            .unwrap_or(DEFAULT_DT);

        let script = match args.get("inputs").and_then(Value::as_str) {
            Some(src) => InputScript::parse(src).map_err(|e| format!("inputs error: {e}"))?,
            None => InputScript::default(),
        };

        let events = simulate_with_inputs(&mut self.world, ticks, dt, &script);
        Ok(format_sim_summary(&self.world, ticks, dt, &events))
    }

    fn tool_get_entity(&self, args: &Value) -> Result<String, String> {
        let id = require_str(args, "id")?;
        get_entity_state(&self.world, id).ok_or_else(|| format!("entity '{id}' not found"))
    }

    fn tool_list_assets(&self, args: &Value) -> String {
        let dir = match args.get("dir").and_then(Value::as_str) {
            Some(d) => PathBuf::from(d),
            None => assets_dir(self.scene_path.as_deref()),
        };
        format_asset_list(&dir.display().to_string(), &list_png_assets(&dir))
    }

    fn tool_get_feedback(&self, args: &Value) -> Result<String, String> {
        let dir = match args.get("dir").and_then(Value::as_str) {
            Some(d) => PathBuf::from(d),
            None => feedback_dir(self.scene_path.as_deref()),
        };
        let clear = args.get("clear").and_then(Value::as_bool).unwrap_or(false);
        let pin_path = dir.join(PIN_FEEDBACK_FILE);
        let ir_path = dir.join(INTENT_IR_FILE);

        let mut out = Vec::new();
        match fs::read_to_string(&pin_path) {
            Ok(text) if !text.trim().is_empty() => {
                let parsed: Value = serde_json::from_str(&text)
                    .map_err(|e| format!("invalid {}: {e}", pin_path.display()))?;
                let pins = match parsed {
                    Value::Array(items) => items,
                    single => vec![single],
                };
                for pin in &pins {
                    out.push(format_pin(pin));
                }
            }
            Ok(_) => {}
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("io error reading '{}': {e}", pin_path.display())),
        }
        match fs::read_to_string(&ir_path) {
            Ok(text) => out.extend(
                text.lines()
                    .map(str::trim)
                    .filter(|l| !l.is_empty())
                    .map(str::to_string),
            ),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("io error reading '{}': {e}", ir_path.display())),
        }

        if clear {
            for path in [&pin_path, &ir_path] {
                if let Err(e) = fs::remove_file(path) {
                    if e.kind() != io::ErrorKind::NotFound {
                        return Err(format!("io error removing '{}': {e}", path.display()));
                    }
                }
            }
        }

        if out.is_empty() {
            Ok("feedback: none".to_string())
        } else {
            Ok(out.join("\n"))
        }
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

fn format_pin(pin: &Value) -> String {
    let id = pin.get("entity_id").and_then(Value::as_str).unwrap_or("?");
    let note = pin.get("note").and_then(Value::as_str).unwrap_or("");
    let pos = pin
        .get("pos")
        .and_then(Value::as_array)
        .map(|p| {
            p.iter()
                .map(|v| {
                    v.as_f64()
                        .map_or("?".to_string(), |f| format!("{}", f as f32))
                })
                .collect::<Vec<_>>()
                .join(",")
        })
        .unwrap_or_default();
    format!("PIN {id} ({pos}): {note}")
}

/// Formats a compact, deduplicated summary of simulation ticks and emitted events.
pub fn format_sim_summary(world: &World, ticks: u32, dt: f32, events: &[SimEvent]) -> String {
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for ev in events {
        let key = match ev {
            SimEvent::Overlap { a, b } => format!("overlap({a}<->{b})"),
            SimEvent::GoalReached { entity, goal } => format!("goal({entity}->{goal})"),
            SimEvent::HazardHit { entity, hazard } => format!("hazard({entity}->{hazard})"),
            SimEvent::OutOfBounds { entity } => format!("oob({entity})"),
            SimEvent::Respawned { entity } => format!("respawn({entity})"),
            SimEvent::GameOver { status } => format!("gameover({})", status_str(*status)),
        };
        *counts.entry(key).or_insert(0) += 1;
    }

    let ev_summary = if counts.is_empty() {
        "none".to_string()
    } else {
        counts
            .into_iter()
            .map(|(k, c)| if c > 1 { format!("{k}x{c}") } else { k })
            .collect::<Vec<_>>()
            .join(", ")
    };

    format!(
        "sim: +{ticks} ticks (tick={}, dt={dt:.4}) status={} events({}): {ev_summary}",
        world.tick,
        status_str(world.status),
        events.len()
    )
}

fn require_str<'a>(args: &'a Value, key: &str) -> Result<&'a str, String> {
    args.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("missing or invalid string '{key}'"))
}

/// `list_assets` output: a count line, then `<file> <w>x<h>` (or `invalid PNG`) per file.
fn format_asset_list(dir: &str, assets: &[motor_core::assets::AssetInfo]) -> String {
    if assets.is_empty() {
        return format!("assets in {dir}: 0 (add PNG files there)");
    }
    let mut lines = vec![format!("assets in {dir}: {}", assets.len())];
    for a in assets {
        if a.is_valid() {
            lines.push(format!("{} {}x{}", a.file, a.width, a.height));
        } else {
            lines.push(format!("{} invalid PNG", a.file));
        }
    }
    lines.join("\n")
}

fn text_content(text: String) -> Vec<Value> {
    vec![json!({ "type": "text", "text": text })]
}

/// Standard base64 (RFC 4648, with padding).
fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "load_scene",
            "description": "Load a .dsl scene file into the active World.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Path to .dsl file" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "save_scene",
            "description": "Serialize the active World to a .dsl file.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "Output .dsl path" }
                },
                "required": ["path"]
            }
        },
        {
            "name": "get_dsl_slice",
            "description": "Return DSL lines for the active World, optionally filtered by substring.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "filter": { "type": "string", "description": "Optional entity/tag filter" }
                }
            }
        },
        {
            "name": "apply_patch",
            "description": "Apply DSL patch lines atomically (all or nothing). One command per line:\n`e <id> @box(w,h,d)|@sphere(r)|@rect(w,h)|@circle(r) at(x,y[,z]) [rot(x,y,z)] [col(#rrggbb)] [img(file.png [frames=N] [fps=F])] [+static +dyn +col +ctrl_basic +patrol(x,y,z..x,y,z v=2) +goal +hazard +<tag>]` add entity\n`def <name> @shape(..) [col(..)] [img(..)] [+static +dyn +col +ctrl_basic +<tag>]` create/replace a reusable element (copies keep their own overrides)\n`e <id> :<name> at(x,y[,z]) [overrides: @shape col img -img +comp -comp +tag -tag]` add a copy of an element\n`p <id> [at(..)] [rot(..)] [col(..)] [@shape(..)] [img(..)|-img] [v=<speed>] [+comp] [-comp]` patch entity; `p <id> :<name>` links it to an element and resets it to the element\n`d <id>` delete entity; `d :<name>` delete element (its copies stay as plain entities)\n`scene <name> [mode=2d|3d] [bg=#rrggbb]`\n`on goal|hazard|oob -> win|lose|respawn|none` gameplay rule\nImages are PNGs relative to the scene's assets/ folder (see list_assets); frames = horizontal sprite-sheet frames.\nExample: `p plat1 v=4 at(4,2,0)`",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "patch_str": { "type": "string", "description": "Newline-separated patch commands" }
                },
                "required": ["patch_str"]
            }
        },
        {
            "name": "simulate",
            "description": "Advance the simulation by N ticks, optionally with scripted player input to play-test +ctrl_basic entities. Stops early on win/lose.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "ticks": { "type": "integer", "minimum": 0 },
                    "dt": { "type": "number", "description": "Timestep in seconds (default 1/60)" },
                    "inputs": { "type": "string", "description": "Comma-separated '<from>-<to>:<keys>' or '<tick>:<keys>' (ticks relative to this call, inclusive); keys = left|right|fwd|back|jump joined by '+'. E.g. '0-90:right,40-42:right+jump'" }
                },
                "required": ["ticks"]
            }
        },
        {
            "name": "probe_spatial",
            "description": "Inspect spatial overlaps, out-of-bounds entities, and positions.",
            "inputSchema": {
                "type": "object",
                "properties": {}
            }
        },
        {
            "name": "get_entity",
            "description": "Compact state of one entity: shape, pos, vel, grounded, patrol, tags, element, img.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "id": { "type": "string", "description": "Entity id" }
                },
                "required": ["id"]
            }
        },
        {
            "name": "get_feedback",
            "description": "Read human feedback from AIFENGINE Studio: viewport pins (PIN <entity> (pos): note) and Intent Board cards (CARD/LINK lines). Looks next to the last loaded/saved scene unless 'dir' is given.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string", "description": "Directory containing pin_feedback.json / intent.ir.txt" },
                    "clear": { "type": "boolean", "description": "Delete the feedback files after reading (mark as handled)" }
                }
            }
        },
        {
            "name": "list_assets",
            "description": "List the PNG images in the scene's assets/ folder with their pixel size (use it to pick img(...) files and sprite-sheet frames).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "dir": { "type": "string", "description": "Optional folder to list instead of the scene's assets/" }
                }
            }
        },
        {
            "name": "capture_frame",
            "description": "Render the active World offscreen and return it as a PNG image. Prefer probe_spatial when text is enough (far fewer tokens).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "width": { "type": "integer", "minimum": 1 },
                    "height": { "type": "integer", "minimum": 1 },
                    "out_path": { "type": "string", "description": "Optional: also write the PNG to this path" }
                }
            }
        }
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        let cases = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (input, expected) in cases {
            assert_eq!(base64_encode(input.as_bytes()), expected);
        }
    }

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
