use motor_core::project::{DirSource, MemSource};
use motor_core::{parse_dsl, GameStatus};
use motor_tools::{apply_patch, list_assets, project_info, simulate, tool_defs, ToolSet};
use serde_json::json;

const ASSISTANT_TOOLS: [&str; 9] = [
    "get_dsl_slice",
    "apply_patch",
    "simulate",
    "probe_spatial",
    "get_entity",
    "get_feedback",
    "list_assets",
    "make_model",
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
        ASSISTANT_TOOLS[..8]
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
fn mcp_set_keeps_all_eleven_tools() {
    let defs = tool_defs(ToolSet::Mcp);
    assert_eq!(defs.len(), 11);
    assert_eq!(
        defs.iter()
            .find(|d| d.name == "make_model")
            .unwrap()
            .input_schema["required"],
        json!(["name"])
    );
    let find = |name: &str| defs.iter().find(|d| d.name == name).unwrap();
    assert_eq!(find("load_scene").input_schema["required"], json!(["path"]));
    assert!(find("capture_frame").input_schema["properties"]
        .get("out_path")
        .is_some());
    assert!(find("capture_frame").input_schema["properties"]
        .get("camera")
        .is_some());
    let assistant_cap = tool_defs(ToolSet::Assistant { images: true })
        .into_iter()
        .find(|d| d.name == "capture_frame")
        .unwrap();
    assert!(assistant_cap.input_schema["properties"]
        .get("camera")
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
    let report = simulate(&world, &json!({"ticks": 300}), None, None).unwrap();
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
    let report = simulate(
        &world,
        &json!({"ticks": 300, "inputs": "0-299:right"}),
        None,
        None,
    )
    .unwrap();
    assert_eq!(report.status, GameStatus::Won);
    assert_eq!(world, before);
}

#[test]
fn simulate_says_where_the_player_ended() {
    let world = parse_dsl(RUNWAY).unwrap();
    let report = simulate(&world, &json!({"ticks": 10}), None, None).unwrap();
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
        None,
        None,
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
    let err = simulate(&world, &json!({"ticks": 5, "tries": many}), None, None).unwrap_err();
    assert!(err.contains("20"), "{err}");
    let err = simulate(
        &world,
        &json!({"ticks": 5, "tries": ["0-x:right"]}),
        None,
        None,
    )
    .unwrap_err();
    assert!(err.contains("try1"), "{err}");
    let err = simulate(&world, &json!({"ticks": 5, "tries": [3]}), None, None).unwrap_err();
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
        None,
        None,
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
    let report = simulate(&world, &json!({"ticks": 30}), None, None).unwrap();
    assert!(report.text.contains("var(n=5)"), "{}", report.text);
    assert!(!report.text.contains("var(n=4)"), "{}", report.text);
}

#[test]
fn simulate_accepts_the_act_key() {
    let world = parse_dsl(LOGIC).unwrap();
    assert!(simulate(&world, &json!({"ticks": 5, "inputs": "1:act"}), None, None).is_ok());
    let schema = tool_defs(ToolSet::Mcp)
        .iter()
        .find(|d| d.name == "simulate")
        .unwrap()
        .input_schema
        .to_string();
    assert!(schema.contains("act = interact"), "{schema}");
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
        "cam <id>",
        "+hp(",
        "touch(",
        "every(",
        "spawn(",
        "interact(",
        "save[(slot)]",
        "load[(slot)]",
        "camera(cam [s])",
        "shake(s)",
        "music=",
        "sound(",
        "restart (from the first scene, nothing kept), quit",
        "sfx(jump=file",
        "-sfx",
        "ui <id>",
        "bar(",
        "button(",
        "screen=pause",
    ] {
        assert!(desc.contains(want), "missing {want}");
    }
    assert!(
        desc.len() < 3950,
        "description grew to {} chars",
        desc.len()
    );
}

fn two_scenes(first: &str) -> MemSource {
    MemSource {
        scenes: vec![
            ("a".into(), format!("scene a mode=2d\n{first}")),
            ("b".into(), "scene b mode=2d".into()),
        ],
        keep: vec![],
        autosave: false,
    }
}

#[test]
fn list_assets_shows_sounds() {
    let dir = std::env::temp_dir().join(format!("orbit-tools-sounds-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let tone = include_bytes!("../../motor-core/tests/data/tone.ogg");
    std::fs::write(dir.join("salto.ogg"), tone).unwrap();
    std::fs::write(dir.join("roto.ogg"), b"nope").unwrap();
    std::fs::write(dir.join("a.png"), b"nope").unwrap();
    let text = list_assets(&dir);
    std::fs::remove_dir_all(&dir).ok();
    assert!(
        text.ends_with(": 3\na.png invalid PNG\nroto.ogg invalid sound\nsalto.ogg sound 0.4s"),
        "{text}"
    );
}

#[test]
fn simulate_reports_sounds() {
    let world = parse_dsl("scene a mode=2d\non every(0.1) -> sound(a.ogg vol=0.5)").unwrap();
    let report = simulate(&world, &json!({"ticks": 12}), None, None).unwrap();
    assert!(report.text.contains("sound(a.ogg)x2"), "{}", report.text);
}

#[test]
fn simulate_reports_save_and_load_events() {
    let src = two_scenes("on start -> save\non timer(0.1) -> load");
    let mut world = parse_dsl(&src.scenes[0].1).unwrap();
    world.logic.scene = Some("a".into());
    let report = simulate(&world, &json!({"ticks": 10}), Some(&src), None).unwrap();
    assert!(report.text.contains("saved(1)"), "{}", report.text);
    assert!(report.text.contains("loaded(1 a)"), "{}", report.text);

    // Loaded with skipped entries includes `skipped=<n>` inside the parentheses.
    let summary = motor_tools::format_sim_summary(
        &world,
        1,
        1.0 / 60.0,
        &[motor_core::SimEvent::GameLoaded {
            slot: "auto".into(),
            scene: "nivel2".into(),
            skipped: 2,
        }],
    );
    assert!(
        summary.contains("loaded(auto nivel2 skipped=2)"),
        "{summary}"
    );
}

#[test]
fn simulate_reports_scene_change() {
    let src = two_scenes("on start -> goto(b)");
    let world = parse_dsl(&src.scenes[0].1).unwrap();
    let report = simulate(&world, &json!({"ticks": 5}), Some(&src), None).unwrap();
    assert!(report.text.contains("scene(b)"), "{}", report.text);
    let report = simulate(
        &world,
        &json!({"ticks": 5, "tries": ["", "1:act"]}),
        Some(&src),
        None,
    )
    .unwrap();
    assert_eq!(
        report.text.matches("scene(b)").count(),
        2,
        "{}",
        report.text
    );
    // Without the game's folder the change cannot happen, and the summary says why.
    let report = simulate(&world, &json!({"ticks": 5}), None, None).unwrap();
    assert!(!report.text.contains("scene(b)"), "{}", report.text);
    assert!(
        report.text.contains("goto(b) not followed"),
        "{}",
        report.text
    );
}

#[test]
fn failed_goto_listed_once() {
    let src = two_scenes(
        "e suelo @rect(20,1) at(0,0) +static +col\ne heroe @rect(1,1) at(0,1) +dyn +col +ctrl_basic\ne meta @rect(3,3) at(0,1) +goal\non goal -> goto(nada)",
    );
    let world = parse_dsl(&src.scenes[0].1).unwrap();
    let report = simulate(&world, &json!({"ticks": 30}), Some(&src), None).unwrap();
    assert_eq!(
        report.text.matches("failed(goto(nada)").count(),
        1,
        "{}",
        report.text
    );
    assert_eq!(report.status, GameStatus::Playing);
}

#[test]
fn project_info_line() {
    let dir = std::env::temp_dir().join(format!("orbit_project_info_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(
        dir.join("a.dsl"),
        "scene a\nvar monedas=0\non goal -> goto(c)\n",
    )
    .unwrap();
    std::fs::write(dir.join("b.dsl"), "scene b\n").unwrap();
    assert_eq!(project_info(&DirSource::open(&dir).unwrap()), None);
    std::fs::write(
        dir.join("proyecto.orbit"),
        "game Mi_juego start=a\nkeep monedas\n",
    )
    .unwrap();
    let line = project_info(&DirSource::open(&dir).unwrap()).unwrap();
    assert!(
        line.starts_with("project Mi_juego start=a keep=monedas scenes=a,b"),
        "{line}"
    );
    assert!(line.contains("warn: a goto(c): no scene"), "{line}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simulate_rejects_actions_the_scene_lacks() {
    let world = parse_dsl("scene t mode=2d\ninput dash=Shift").unwrap();
    assert!(simulate(&world, &json!({"ticks": 5, "inputs": "1:dash"}), None, None).is_ok());
    let err = simulate(&world, &json!({"ticks": 5, "inputs": "1:dsah"}), None, None).unwrap_err();
    assert!(err.contains("unknown action 'dsah'"), "{err}");
    let err = simulate(
        &world,
        &json!({"ticks": 5, "tries": ["1:dash", "1:fly"]}),
        None,
        None,
    )
    .unwrap_err();
    assert!(err.starts_with("try2"), "{err}");
}

#[test]
fn simulate_reports_unfollowed_save() {
    let world = parse_dsl("scene a mode=2d\non start -> save\n").unwrap();
    let report = simulate(&world, &json!({"ticks": 5}), None, None).unwrap();
    assert!(
        report
            .text
            .contains("save not followed: save the scene in the game's folder first"),
        "{}",
        report.text
    );

    let custom = parse_dsl("scene a mode=2d\non start -> save(2), load(auto)\n").unwrap();
    let report = simulate(&custom, &json!({"ticks": 5}), None, None).unwrap();
    assert!(
        report
            .text
            .contains("save(2) not followed: save the scene in the game's folder first"),
        "{}",
        report.text
    );
    assert!(
        report
            .text
            .contains("load(auto) not followed: save the scene in the game's folder first"),
        "{}",
        report.text
    );

    let report = simulate(&world, &json!({"ticks": 5, "tries": [""]}), None, None).unwrap();
    assert!(
        report
            .text
            .contains("save not followed: save the scene in the game's folder first"),
        "{}",
        report.text
    );
}

#[test]
fn simulate_uses_scene_name() {
    let dir = std::env::temp_dir().join(format!("orbit_sim_scene_name_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let dsl = "scene a mode=2d\n\
               e hero @rect(1,1) at(0,0) +ctrl_basic\n\
               e altar @rect(1,1) at(0.5,0)\n\
               on interact(hero altar) -> save\n\
               on timer(0.1) -> load\n";
    let simple = "scene a mode=2d\non start -> save\n";
    std::fs::write(dir.join("a.dsl"), simple).unwrap();
    let src = DirSource::open(&dir).unwrap();

    let world = parse_dsl(simple).unwrap();
    assert_eq!(world.logic.scene, None);
    let report = simulate(&world, &json!({"ticks": 5}), Some(&src), Some("a")).unwrap();
    assert!(report.text.contains("saved(1)"), "{}", report.text);

    // Each try in `tries` gets a fresh in-memory save store.
    std::fs::write(dir.join("a.dsl"), dsl).unwrap();
    let world = parse_dsl(dsl).unwrap();
    let report = simulate(
        &world,
        &json!({"ticks": 10, "tries": ["1:act", ""]}),
        Some(&src),
        Some("a"),
    )
    .unwrap();
    let lines: Vec<&str> = report.text.lines().collect();
    assert_eq!(lines.len(), 2, "{}", report.text);
    assert!(lines[0].contains("saved(1)"), "{}", lines[0]);
    assert!(lines[0].contains("loaded(1 a)"), "{}", lines[0]);
    assert!(
        lines[1].contains("failed(load: no saved game in slot 1)"),
        "{}",
        lines[1]
    );

    // SIMULATE_DESC mentions the fresh in-memory save store.
    let desc = tool_defs(ToolSet::Mcp)
        .iter()
        .find(|d| d.name == "simulate")
        .unwrap()
        .description;
    assert!(
        desc.contains("save/load in the run use a fresh in-memory store"),
        "{desc}"
    );

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn simulate_lists_camera_events() {
    let world = parse_dsl(
        "scene t mode=3d\n\
         cam a follow=h\n\
         cam b at(5,5,5) look=h\n\
         e h @box(1,1,1) at(0,0,0)\n\
         on start -> camera(b 2), shake(0.3)\n",
    )
    .unwrap();
    let report = simulate(&world, &json!({"ticks": 5}), None, None).unwrap();
    assert!(report.text.contains("camera(b)"), "{}", report.text);
    assert!(report.text.contains("shake(0.3)"), "{}", report.text);
}

#[test]
fn simulate_lists_restart_and_quit() {
    let world =
        parse_dsl("scene t mode=2d\non press(jump) -> restart\non timer(0.1) -> quit\n").unwrap();
    let report = simulate(
        &world,
        &json!({"ticks": 30, "inputs": "2:jump"}),
        None,
        None,
    )
    .unwrap();
    assert!(report.text.contains("restart"), "{}", report.text);
    assert!(report.text.contains("quit"), "{}", report.text);
    assert!(report.text.contains("tick=6"), "{}", report.text);
}

#[test]
fn summary_lists_the_interface() {
    let mut world = parse_dsl(
        "scene menu mode=2d music=tema.ogg\n\
         var monedas=0 max=5\n\
         cam principal follow=h\n\
         ui marcador text(Monedas: {monedas})\n\
         ui vida bar(hp)\n\
         ui jugar button(Jugar) -> goto(nivel)\n\
         ui pausa button(Seguir) screen=pause\n\
         ui cartel text(Ganaste) screen=won\n\
         ui volver button(Volver) screen=won -> goto(menu)\n\
         e h @rect(1,1) at(0,0) +ctrl_basic\n",
    )
    .unwrap();

    let playing = motor_core::inspect_world_summary(&world);
    assert!(
        playing.contains(" cams:principal* ui:marcador,vida buttons:jugar music:tema.ogg"),
        "{playing}"
    );
    assert!(!playing.contains("pausa"), "{playing}");
    assert!(!playing.contains("volver"), "{playing}");

    world.status = GameStatus::Won;
    let won = motor_core::inspect_world_summary(&world);
    assert!(
        won.contains(" cams:principal* ui:cartel buttons:volver music:tema.ogg status:won"),
        "{won}"
    );

    world.status = GameStatus::Lost;
    let lost = motor_core::inspect_world_summary(&world);
    assert!(!lost.contains(" ui:"), "{lost}");
    assert!(!lost.contains(" buttons:"), "{lost}");

    let only_text = parse_dsl("scene t mode=2d\nui a text(Hola)\n").unwrap();
    let s = motor_core::inspect_world_summary(&only_text);
    assert!(s.contains(" ui:a"), "{s}");
    assert!(!s.contains(" buttons:"), "{s}");

    let only_btn = parse_dsl("scene t mode=2d\nui a button(Ir) -> restart\n").unwrap();
    let s = motor_core::inspect_world_summary(&only_btn);
    assert!(!s.contains(" ui:"), "{s}");
    assert!(s.contains(" buttons:a"), "{s}");

    // `simulate` lists `click(jugar)` before `scene(nivel)` and allows clicks on buttons from
    // another scene.
    let src = MemSource {
        scenes: vec![
            (
                "menu".into(),
                "scene menu mode=2d\nui jugar button(Jugar) -> goto(nivel)\n".into(),
            ),
            (
                "nivel".into(),
                "scene nivel mode=2d\nui volver button(Volver) screen=won -> goto(menu)\non timer(0.1) -> win\n".into(),
            ),
        ],
        keep: vec![],
        autosave: false,
    };
    let menu = parse_dsl(&src.scenes[0].1).unwrap();
    let report = simulate(
        &menu,
        &json!({"ticks": 30, "inputs": "5:click(jugar),20:click(volver)"}),
        Some(&src),
        Some("menu"),
    )
    .unwrap();
    let click_pos = report
        .text
        .find("click(jugar)")
        .unwrap_or_else(|| panic!("missing click(jugar) in:\n{}", report.text));
    let scene_pos = report
        .text
        .find("scene(nivel)")
        .unwrap_or_else(|| panic!("missing scene(nivel) in:\n{}", report.text));
    assert!(click_pos < scene_pos, "{}", report.text);

    // Without a folder, a button's `goto` stays pending and is reported as not followed.
    let report = simulate(
        &menu,
        &json!({"ticks": 10, "inputs": "2:click(jugar)"}),
        None,
        None,
    )
    .unwrap();
    assert!(report.text.contains("click(jugar)"), "{}", report.text);
    assert!(
        report.text.contains("goto(nivel) not followed"),
        "{}",
        report.text
    );

    // `simulate` schema documents `click(<button id>)`.
    let schema = tool_defs(ToolSet::Mcp)
        .iter()
        .find(|d| d.name == "simulate")
        .unwrap()
        .input_schema
        .to_string();
    assert!(schema.contains("click(<button id>)"), "{schema}");
}
