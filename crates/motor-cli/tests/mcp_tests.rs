use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{json, Value};

fn motor_cli_bin() -> &'static str {
    env!("CARGO_BIN_EXE_motor-cli")
}

#[test]
fn mcp_stdio_roundtrip_and_tools() {
    let mut child = Command::new(motor_cli_bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("failed to spawn motor-cli");

    let requests = [
        json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": { "name": "test-client", "version": "0.1.0" }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized"
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "ping"
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/list"
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "apply_patch",
                "arguments": {
                    "patch_str": "scene test_scene mode=3d\ne floor @box(20,1,20) at(0,-0.5,0) +static +col\ne hero @box(1,2,1) at(0,3,0) +dyn +col"
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "simulate",
                "arguments": {
                    "ticks": 120
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "probe_spatial",
                "arguments": {}
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "get_dsl_slice",
                "arguments": {
                    "filter": "hero"
                }
            }
        }),
        json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "apply_patch",
                "arguments": {
                    "patch_str": "invalid_command foo"
                }
            }
        }),
    ];

    {
        let mut stdin = child.stdin.take().expect("stdin should be piped");
        for req in &requests {
            writeln!(stdin, "{req}").expect("failed to write request");
        }
        stdin.flush().expect("failed to flush stdin");
    }

    let output = child
        .wait_with_output()
        .expect("failed to wait on motor-cli");
    assert!(
        output.status.success(),
        "motor-cli exited with {}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = String::from_utf8(output.stdout).expect("stdout must be UTF-8");
    let lines: Vec<&str> = stdout.lines().filter(|l| !l.trim().is_empty()).collect();

    // notifications/initialized produces no response, so 8 responses total.
    assert_eq!(lines.len(), 8, "unexpected responses:\n{stdout}");

    let responses: Vec<Value> = lines
        .iter()
        .map(|l| serde_json::from_str(l).expect("each line must be valid JSON"))
        .collect();

    // 1. initialize
    assert_eq!(responses[0]["jsonrpc"], "2.0");
    assert_eq!(responses[0]["id"], 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2024-11-05");
    assert_eq!(
        responses[0]["result"]["capabilities"],
        json!({ "tools": {} })
    );
    assert_eq!(responses[0]["result"]["serverInfo"]["name"], "orbit-engine");

    // 2. ping
    assert_eq!(responses[1]["id"], 2);
    assert_eq!(responses[1]["result"], json!({}));

    // 3. tools/list
    assert_eq!(responses[2]["id"], 3);
    let tools = responses[2]["result"]["tools"]
        .as_array()
        .expect("tools must be an array");
    let names: Vec<&str> = tools
        .iter()
        .filter_map(|t| t.get("name").and_then(Value::as_str))
        .collect();
    for expected in [
        "load_scene",
        "save_scene",
        "get_dsl_slice",
        "apply_patch",
        "simulate",
        "probe_spatial",
        "capture_frame",
        "list_assets",
        "make_model",
    ] {
        assert!(names.contains(&expected), "missing tool {expected}");
    }
    let patch_doc = tools
        .iter()
        .find(|t| t["name"] == "apply_patch")
        .and_then(|t| t["description"].as_str())
        .expect("apply_patch description");
    for needle in ["def <name>", "e <id> :<name>", "img(", "mdl(", "d :<name>"] {
        assert!(patch_doc.contains(needle), "apply_patch doc lacks {needle}");
    }

    // 4. apply_patch (valid)
    assert_eq!(responses[3]["id"], 4);
    assert!(responses[3]["result"]["isError"].is_null());

    // 5. simulate
    assert_eq!(responses[4]["id"], 5);
    let sim_text = responses[4]["result"]["content"][0]["text"]
        .as_str()
        .expect("simulate text");
    assert!(
        sim_text.contains("+120 ticks"),
        "unexpected sim output: {sim_text}"
    );

    // 6. probe_spatial
    assert_eq!(responses[5]["id"], 6);
    let probe_text = responses[5]["result"]["content"][0]["text"]
        .as_str()
        .expect("probe text");
    assert!(
        probe_text.contains("hero"),
        "probe should mention hero: {probe_text}"
    );

    // 7. get_dsl_slice
    assert_eq!(responses[6]["id"], 7);
    let slice_text = responses[6]["result"]["content"][0]["text"]
        .as_str()
        .expect("slice text");
    assert!(
        slice_text.contains("hero"),
        "slice should contain hero: {slice_text}"
    );
    assert!(
        !slice_text.contains("floor"),
        "slice should filter out floor: {slice_text}"
    );

    // 8. apply_patch (invalid -> isError: true)
    assert_eq!(responses[7]["id"], 8);
    assert_eq!(responses[7]["result"]["isError"], true);
}

#[test]
fn cli_run_subcommand_simulates_scene() {
    let temp_path = std::env::temp_dir().join("orbit_engine_cli_test_scene.dsl");
    let dsl = "scene cli_run mode=3d\ne floor @box(20,1,20) at(0,-0.5,0) +static +col\ne ball @sphere(0.5) at(0,3,0) +dyn +col\n";
    std::fs::write(&temp_path, dsl).expect("write temp dsl");

    let output = Command::new(motor_cli_bin())
        .args(["run", temp_path.to_str().unwrap(), "--ticks", "60"])
        .output()
        .expect("failed to run motor-cli run");

    let _ = std::fs::remove_file(&temp_path);

    assert!(
        output.status.success(),
        "motor-cli run failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8(output.stdout).expect("stdout UTF-8");
    assert!(
        stdout.contains("scene:cli_run(3d)"),
        "missing summary: {stdout}"
    );
    assert!(stdout.contains("+60 ticks"), "missing sim ticks: {stdout}");
    assert!(stdout.contains("ball"), "missing probe output: {stdout}");
}

/// Sends `requests` to a fresh `motor-cli mcp` and returns the responses with an id.
fn mcp_session(requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new(motor_cli_bin())
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("failed to spawn motor-cli");
    {
        let stdin = child.stdin.as_mut().unwrap();
        for r in requests {
            writeln!(stdin, "{r}").unwrap();
        }
    }
    drop(child.stdin.take());
    let out = child.wait_with_output().unwrap();
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|v| v.get("id").is_some())
        .collect()
}

#[test]
fn make_model_needs_a_scene_file_first() {
    let call = |id: u64| {
        json!({"jsonrpc": "2.0", "id": id, "method": "tools/call",
               "params": {"name": "make_model", "arguments": {"name": "casa", "code": "x = box(1,1,1)"}}})
    };
    let responses = mcp_session(&[call(1)]);
    let result = &responses[0]["result"];
    assert_eq!(result["isError"], true);
    let text = result["content"][0]["text"].as_str().unwrap();
    assert!(text.contains("load_scene"), "{text}");
}
