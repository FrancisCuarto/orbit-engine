//! `examples/faro_astral`: its files are complete and a script plays it to the end.

use std::collections::BTreeSet;
use std::path::PathBuf;

use motor_core::assets::{asset_refs, list_assets};
use motor_core::project::{check_project, simulate_game, DirSource, SceneSource};
use motor_core::{serialize_dsl, GameStatus, InputScript, SimEvent};

/// From the title to the lighthouse: the 9 fragments, every switch and gate, damage and hearts.
const SCRIPT: &str = "\
0-60:fwd,\
61-89:fwd,90-91:jump+fwd,92-129:fwd,170-176:fwd,177-178:jump+fwd,179-214:fwd,\
255-261:fwd,262-263:jump+fwd,264-299:fwd,340-359:left,360-361:jump+left,362-394:left,\
440-449:right,450-451:jump+right,452-495:right,541-560:right,561-562:jump+right,563-593:right,\
639-647:right,648-649:jump+right,650-690:right,736-737:interact,738-757:left,\
774-775:jump+left,776-807:left,860-868:left,869-870:jump+left,871-911:left,\
960-979:fwd,980-981:jump+fwd,982-1023:fwd,1069-1077:fwd,\
1078-1084:fwd,1085-1102:left,1103-1104:jump+left,1105-1164:left,\
1190-1191:jump+left+fwd,1192-1203:left+fwd,1204-1233:left,1280-1295:left,\
1296-1297:interact,1298-1309:back,1310-1339:right,1340-1341:jump+right,1342-1367:right,\
1493-1494:jump+right,1495-1540:right,1586-1607:right,1608-1609:jump+right,1610-1653:right,\
1699-1718:right,1774-1775:jump+right,1776-1797:right,1918-1919:jump+right,1920-1951:right,\
2004-2019:back,2020-2027:right,2028-2055:fwd,2056-2069:back,2070-2075:right,\
2076-2077:interact,2078-2099:left,2100-2101:jump+left,2102-2161:left,\
2220-2241:left,2242-2243:jump+left,2244-2289:left,2335-2354:fwd,2355-2356:jump+fwd,\
2357-2390:fwd,2436-2445:fwd,2446-2447:jump+fwd,2448-2491:fwd,\
2492-2521:fwd,2567-2568:jump+fwd,2569-2604:fwd,2645-2646:jump+fwd+left,\
2647-2658:fwd+left,2659-2688:fwd,2729-2738:fwd,2739-2740:jump+left,2741-2778:left,\
2819-2820:interact,2821-2832:right,2878-2879:jump+right,2880-2923:right,\
2964-2979:fwd,2980-2981:jump+fwd,2982-3019:fwd,3060-3069:fwd,3070-3071:jump+fwd,\
3072-3113:fwd,3154-3171:fwd,3172-3173:interact";

fn folder() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/faro_astral")
}

#[test]
fn every_file_is_valid_and_used() {
    let src = DirSource::open(&folder()).unwrap();
    assert_eq!(check_project(&src), []);
    let mut used = BTreeSet::new();
    for file in ["elements", "title", "isla1", "isla2", "isla3"] {
        let text = std::fs::read_to_string(folder().join(format!("{file}.dsl"))).unwrap();
        used.extend(asset_refs(&text));
    }
    let assets = list_assets(&folder().join("assets"));
    for asset in &assets {
        assert!(asset.is_valid(), "{}", asset.file);
    }
    let files: BTreeSet<String> = assets.into_iter().map(|a| a.file).collect();
    assert_eq!(files, used);
}

#[test]
fn it_is_won_with_a_script() {
    let src = DirSource::open(&folder()).unwrap();
    let mut world = src.load("title").unwrap();
    let script = InputScript::parse(SCRIPT).unwrap();
    let events = simulate_game(&mut world, 3304, 1.0 / 60.0, &script, &src);

    assert_eq!(world.config.name, "isla3");
    assert_eq!(world.status, GameStatus::Won);
    assert_eq!(world.var("Fragmentos").unwrap().value, 9.0);
    assert!(serialize_dsl(&world).contains("mdl(lighthouse_lit.glb)"));
    assert_eq!(world.logic.camera.as_deref(), Some("vista_faro"));
    let failed = |e: &&SimEvent| matches!(e, SimEvent::ActionFailed { .. });
    assert_eq!(events.iter().find(failed), None);
    assert!(events.iter().any(|e| matches!(e, SimEvent::Shake { .. })));

    let heard: BTreeSet<&str> = events
        .iter()
        .filter_map(|e| match e {
            SimEvent::Sound { file, .. } => file.strip_prefix("sfx_")?.strip_suffix(".wav"),
            _ => None,
        })
        .collect();
    let all = "gate_open heal hurt jump portal shard switch victory";
    assert_eq!(heard, all.split(' ').collect());
}
