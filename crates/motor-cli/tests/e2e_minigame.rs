use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn send_rpc(
    stdin: &mut impl Write,
    reader: &mut BufReader<impl std::io::Read>,
    req: serde_json::Value,
) -> serde_json::Value {
    let line = serde_json::to_string(&req).unwrap();
    writeln!(stdin, "{line}").unwrap();
    stdin.flush().unwrap();

    let mut resp_line = String::new();
    reader.read_line(&mut resp_line).unwrap();
    serde_json::from_str(&resp_line).unwrap()
}

#[test]
fn e2e_minigame_via_mcp_patches_and_probes() {
    let tmp_dir = std::env::temp_dir().join("orbit_engine_e2e_test");
    std::fs::create_dir_all(&tmp_dir).unwrap();
    let dsl_path = tmp_dir.join("e2e_minigame.dsl");
    let png_path = tmp_dir.join("e2e_frame.png");

    let mut child = Command::new(env!("CARGO_BIN_EXE_motor-cli"))
        .arg("mcp")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("failed to spawn motor-cli mcp");

    let mut stdin = child.stdin.take().unwrap();
    let mut reader = BufReader::new(child.stdout.take().unwrap());

    // 1. Initialize MCP session
    let init_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {}
        }),
    );
    assert_eq!(init_resp["result"]["serverInfo"]["name"], "orbit-engine");

    // 2. Build mini-game scene using ONLY atomic patches
    let build_patch = "\
scene minigame mode=3d bg=#121218
e floor @box(24,1,10) at(0,-0.5,0) col(#2a2a35) +static +col
e player @box(1,2,1) at(-4,3,0) col(#4cc9f0) +dyn +col +ctrl_basic
e plat1 @box(4,0.5,2) at(0,1.5,0) col(#f72585) +col +patrol(0,1.5,0..5,1.5,0 v=2.5)
e goal @sphere(0.8) at(6,1.2,0) col(#ffd166) +static +col +goal";

    let patch_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/call",
            "params": {
                "name": "apply_patch",
                "arguments": { "patch_str": build_patch }
            }
        }),
    );
    assert_ne!(patch_resp["result"]["isError"], true);
    let patch_text = patch_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        patch_text.contains("+4"),
        "unexpected patch output: {patch_text}"
    );

    // 3. Simulate 120 ticks (player falls onto floor, plat1 patrols)
    let sim_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 3,
            "method": "tools/call",
            "params": {
                "name": "simulate",
                "arguments": { "ticks": 120 }
            }
        }),
    );
    let sim_text = sim_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        sim_text.contains("tick=120"),
        "expected tick=120: {sim_text}"
    );

    // 4. Probe spatial state symbolically (zero images needed)
    let probe_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 4,
            "method": "tools/call",
            "params": {
                "name": "probe_spatial",
                "arguments": {}
            }
        }),
    );
    let probe_text = probe_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        probe_text.contains("player"),
        "probe missing player: {probe_text}"
    );
    assert!(
        probe_text.contains("plat1"),
        "probe missing plat1: {probe_text}"
    );

    // 5. Patch goal where the player lands and verify GoalReached (simulate starts from the scene)
    let goal_patch_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 5,
            "method": "tools/call",
            "params": {
                "name": "apply_patch",
                "arguments": { "patch_str": "p goal at(-4,1,0)" }
            }
        }),
    );
    assert_ne!(goal_patch_resp["result"]["isError"], true);

    let sim2_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 6,
            "method": "tools/call",
            "params": {
                "name": "simulate",
                "arguments": { "ticks": 120 }
            }
        }),
    );
    let sim2_text = sim2_resp["result"]["content"][0]["text"].as_str().unwrap();
    assert!(
        sim2_text.contains("goal") || sim2_text.contains("GoalReached"),
        "expected goal event: {sim2_text}"
    );

    // 6. Save scene to disk
    let save_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": {
                "name": "save_scene",
                "arguments": { "path": dsl_path.to_str().unwrap() }
            }
        }),
    );
    assert_ne!(save_resp["result"]["isError"], true);
    assert!(dsl_path.exists());

    // 7. Capture frame offscreen PNG on demand
    let cap_resp = send_rpc(
        &mut stdin,
        &mut reader,
        serde_json::json!({
            "jsonrpc": "2.0",
            "id": 8,
            "method": "tools/call",
            "params": {
                "name": "capture_frame",
                "arguments": {
                    "width": 320,
                    "height": 240,
                    "out_path": png_path.to_str().unwrap()
                }
            }
        }),
    );
    assert_ne!(cap_resp["result"]["isError"], true);
    let png_bytes = std::fs::read(&png_path).unwrap();
    assert!(png_bytes.starts_with(b"\x89PNG\r\n\x1a\n"));

    drop(stdin);
    let status = child.wait().unwrap();
    assert!(status.success());

    let _ = std::fs::remove_dir_all(&tmp_dir);
}
