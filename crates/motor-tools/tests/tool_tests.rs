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
    let world = parse_dsl(
        "scene t mode=2d\n\
         e floor @rect(10,1) at(0,-0.5) +static +col\n\
         e player @rect(1,1) at(0,3) +dyn +col +ctrl_basic\n\
         e goal @rect(1,1) at(0,0.5) +goal\n\
         on goal -> win\n",
    )
    .unwrap();
    let report = simulate(&world, &json!({"ticks": 300})).unwrap();
    assert_eq!(report.status, GameStatus::Won);
    assert!(report.text.starts_with("sim: +"), "{}", report.text);
}

const RUNWAY: &str = "scene t mode=2d\n\
     e floor @rect(10,1) at(0,-0.5) +static +col\n\
     e player @rect(1,1) at(-3,0.5) +dyn +col +ctrl_basic\n\
     e goal @rect(1,1) at(3,0.5) +goal\n\
     on goal -> win\n\
     on oob -> lose\n";

#[test]
fn simulate_leaves_the_scene_unchanged() {
    let world = parse_dsl(RUNWAY).unwrap();
    let before = world.clone();
    let report = simulate(&world, &json!({"ticks": 300, "inputs": "0-299:right"})).unwrap();
    assert_eq!(report.status, GameStatus::Won);
    assert_eq!(world, before);
}

#[test]
fn simulate_says_where_the_player_ended() {
    let world = parse_dsl(RUNWAY).unwrap();
    let report = simulate(&world, &json!({"ticks": 10})).unwrap();
    assert!(
        report.text.contains("player pos=(-3,0.5"),
        "{}",
        report.text
    );
    assert!(report.text.contains("grounded=true"), "{}", report.text);
}

#[test]
fn simulate_runs_several_tries_from_the_same_start() {
    let world = parse_dsl(RUNWAY).unwrap();
    let report = simulate(
        &world,
        &json!({"ticks": 600, "tries": ["0-599:right", "0-599:left", ""]}),
    )
    .unwrap();
    let lines: Vec<&str> = report.text.lines().collect();
    assert_eq!(lines.len(), 3, "{}", report.text);
    assert!(
        lines[0].starts_with("try1 [0-599:right] status=won"),
        "{}",
        lines[0]
    );
    assert!(lines[0].contains("goal(player->goal)"), "{}", lines[0]);
    assert!(lines[1].contains("status=lost"), "{}", lines[1]);
    assert!(lines[1].contains("oob(player)"), "{}", lines[1]);
    assert!(
        lines[2].starts_with("try3 [none] status=playing"),
        "{}",
        lines[2]
    );
    assert!(
        !report.text.contains("overlap("),
        "tries stay short: {}",
        report.text
    );
}

#[test]
fn simulate_rejects_bad_tries() {
    let world = parse_dsl(RUNWAY).unwrap();
    let many: Vec<String> = (0..21).map(|_| "0:right".to_string()).collect();
    let err = simulate(&world, &json!({"ticks": 5, "tries": many})).unwrap_err();
    assert!(err.contains("20"), "{err}");
    let err = simulate(&world, &json!({"ticks": 5, "tries": ["0-x:right"]})).unwrap_err();
    assert!(err.contains("try1"), "{err}");
    let err = simulate(&world, &json!({"ticks": 5, "tries": [3]})).unwrap_err();
    assert!(err.contains("tries"), "{err}");
}

const LOGIC: &str = "scene t mode=2d\n\
     var monedas=0\n\
     def bicho @rect(1,1)\n\
     e floor @rect(60,1) at(0,-0.5) +static +col\n\
     e heroe @rect(1,1) at(0,0.5) +dyn +col +ctrl_basic +hp(2)\n\
     e moneda1 @circle(0.3) at(2,0.5) +moneda\n\
     e viejo @rect(1,1) at(-1.6,0.5)\n\
     e lava @rect(8,1) at(9,0.5) +hazard\n\
     on touch(heroe +moneda) -> destroy(other), add(monedas 1)\n\
     on interact(heroe viejo) -> spawn(:bicho at(-5,3)), p(viejo @blob(1))\n\
     on dead(heroe) -> lose\n";

#[test]
fn simulate_reports_logic_events_compactly() {
    let world = parse_dsl(LOGIC).unwrap();
    let report = simulate(
        &world,
        &json!({"ticks": 400, "inputs": "2:act,10-399:right"}),
    )
    .unwrap();
    let text = &report.text;
    for want in [
        "var(monedas=1)",
        "destroyed(moneda1)",
        "interact(heroe->viejo)",
        "spawned(bicho_1)",
        "hurt(heroe 1/2)",
        "hurt(heroe 0/2)",
        "dead(heroe)",
        "failed(interact(heroe viejo):",
    ] {
        assert!(text.contains(want), "missing {want} in:\n{text}");
    }
    assert!(!text.contains("touch("), "touches are noise: {text}");
    assert_eq!(report.status, GameStatus::Lost);
}

#[test]
fn simulate_shows_only_the_last_value_of_each_variable() {
    let world = parse_dsl("scene t mode=2d\nvar n=0\non every(0.1) -> add(n 1)\n").unwrap();
    let report = simulate(&world, &json!({"ticks": 30})).unwrap();
    assert!(report.text.contains("var(n=5)"), "{}", report.text);
    assert!(!report.text.contains("var(n=4)"), "{}", report.text);
}

#[test]
fn simulate_accepts_the_act_key() {
    let world = parse_dsl(LOGIC).unwrap();
    assert!(simulate(&world, &json!({"ticks": 5, "inputs": "1:act"})).is_ok());
    let schema = tool_defs(ToolSet::Mcp)
        .iter()
        .find(|d| d.name == "simulate")
        .unwrap()
        .input_schema
        .to_string();
    assert!(schema.contains("jump|act"), "{schema}");
}

#[test]
fn apply_patch_description_mentions_logic() {
    let desc = tool_defs(ToolSet::Mcp)
        .iter()
        .find(|d| d.name == "apply_patch")
        .unwrap()
        .description;
    for want in [
        "var <name>=",
        "+hp(",
        "touch(",
        "every(",
        "spawn(",
        "interact(",
    ] {
        assert!(desc.contains(want), "missing {want}");
    }
    assert!(
        desc.len() < 2600,
        "description grew to {} chars",
        desc.len()
    );
}
