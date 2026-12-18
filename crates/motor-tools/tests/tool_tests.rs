use motor_core::{parse_dsl, GameStatus};
use motor_tools::{apply_patch, simulate, tool_defs, ToolSet};
use serde_json::json;

const ASSISTANT_TOOLS: [&str; 8] = [
    "get_dsl_slice",
    "apply_patch",
    "simulate",
    "probe_spatial",
    "get_entity",
    "get_feedback",
    "list_assets",
    "capture_frame",
];

fn names(set: ToolSet) -> Vec<&'static str> {
    tool_defs(set).iter().map(|d| d.name).collect()
}

fn property_names(set: ToolSet) -> Vec<String> {
    tool_defs(set)
        .iter()
        .flat_map(|d| {
            d.input_schema["properties"]
                .as_object()
                .map(|p| p.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        })
        .collect()
}

#[test]
fn assistant_set_has_only_game_tools() {
    assert_eq!(names(ToolSet::Assistant { images: true }), ASSISTANT_TOOLS);
    assert_eq!(
        names(ToolSet::Assistant { images: false }),
        ASSISTANT_TOOLS[..7]
    );
    for images in [true, false] {
        for prop in property_names(ToolSet::Assistant { images }) {
            assert!(
                !["path", "out_path", "dir", "clear"].contains(&prop.as_str()),
                "assistant tool exposes '{prop}'"
            );
        }
    }
}

#[test]
fn mcp_set_keeps_all_ten_tools() {
    let defs = tool_defs(ToolSet::Mcp);
    assert_eq!(defs.len(), 10);
    let find = |name: &str| defs.iter().find(|d| d.name == name).unwrap();
    assert_eq!(find("load_scene").input_schema["required"], json!(["path"]));
    assert!(find("capture_frame").input_schema["properties"]
        .get("out_path")
        .is_some());
    assert!(find("get_feedback").input_schema["properties"]
        .get("clear")
        .is_some());
    let mcp = find("apply_patch").to_mcp_json();
    assert_eq!(mcp["name"], "apply_patch");
    assert!(mcp.get("inputSchema").is_some());
}

#[test]
fn apply_patch_error_leaves_world_untouched() {
    let mut world = parse_dsl("scene t mode=2d\ne a @rect(1,1) at(0,0)\n").unwrap();
    let before = world.clone();
    let err = apply_patch(
        &mut world,
        &json!({"patch_str": "e b @rect(1,1) at(1,0)\ne x @nope"}),
    )
    .unwrap_err();
    assert!(err.starts_with("patch error:"), "{err}");
    assert_eq!(world, before);
    let missing = apply_patch(&mut world, &json!({})).unwrap_err();
    assert!(missing.contains("patch_str"), "{missing}");
}

#[test]
fn simulate_reports_the_final_status() {
    let mut world = parse_dsl(
        "scene t mode=2d\n\
         e floor @rect(10,1) at(0,-0.5) +static +col\n\
         e player @rect(1,1) at(0,3) +dyn +col +ctrl_basic\n\
         e goal @rect(1,1) at(0,0.5) +goal\n\
         on goal -> win\n",
    )
    .unwrap();
    let report = simulate(&mut world, &json!({"ticks": 300})).unwrap();
    assert_eq!(report.status, GameStatus::Won);
    assert!(report.text.starts_with("sim: +"), "{}", report.text);
}
