use motor_core::{
    parse_dsl, parse_project, serialize_dsl, serialize_project, validate_scene_ref, Project,
};

#[test]
fn project_roundtrip() {
    let p = parse_project("# c\ngame La_isla start=nivel1.dsl\n\nkeep monedas\nkeep hp\n").unwrap();
    assert_eq!(
        p,
        Project {
            name: "La_isla".into(),
            start: "nivel1".into(),
            keep: vec!["monedas".into(), "hp".into()],
            autosave: false,
        }
    );
    let text = serialize_project(&p);
    assert_eq!(text, "game La_isla start=nivel1\nkeep monedas hp\n");
    assert_eq!(parse_project(&text).unwrap(), p);
    let bare = parse_project("game x start=a").unwrap();
    assert_eq!(serialize_project(&bare), "game x start=a\n");
}

#[test]
fn project_autosave_roundtrip() {
    let with = parse_project("game J start=a autosave\n").unwrap();
    assert!(with.autosave);
    let text = serialize_project(&with);
    assert_eq!(text, "game J start=a autosave\n");
    assert_eq!(parse_project(&text).unwrap(), with);

    let without = parse_project("game J start=a\n").unwrap();
    assert!(!without.autosave);
    let text = serialize_project(&without);
    assert_eq!(text, "game J start=a\n");
    assert!(!text.contains("autosave"));

    assert!(parse_project("game J start=a otra\n").is_err());
    assert!(parse_project("game J start=a autosave extra\n").is_err());
}

#[test]
fn project_errors() {
    assert!(parse_project("keep a\n").unwrap_err().contains("game"));
    assert!(parse_project("game a start=x\ngame b start=y\n").is_err());
    assert!(parse_project("game x\n").unwrap_err().contains("start="));
    assert!(parse_project("foo\n").unwrap_err().contains("line 1"));
    assert!(parse_project("game x start=a\nkeep 1x\n").is_err());
    assert!(parse_project("game x start=../a\n").is_err());
}

#[test]
fn scene_ref_rejects_paths() {
    assert_eq!(validate_scene_ref("nivel-2").unwrap(), "nivel-2");
    assert_eq!(validate_scene_ref("n_3.dsl").unwrap(), "n_3");
    for bad in ["../x", "a/b", "a\\b", "/abs", "", "x.png", ".dsl", "a b"] {
        assert!(
            validate_scene_ref(bad).is_err(),
            "{bad:?} should be rejected"
        );
    }
}

#[test]
fn goto_action_roundtrip() {
    let src = "scene s mode=2d\ne puerta @rect(1,1) at(0,0)\non goal -> goto(nivel2)\non start -> goto(fin.dsl at=puerta)\n";
    let w = parse_dsl(src).unwrap();
    let out = serialize_dsl(&w);
    assert!(out.contains("on goal -> goto(nivel2)"), "{out}");
    assert!(out.contains("on start -> goto(fin at=puerta)"), "{out}");
    assert_eq!(parse_dsl(&out).unwrap().rules, w.rules);
}

#[test]
fn goto_bad_ref_is_parse_error() {
    assert!(parse_dsl("scene s\non goal -> goto(../x)").is_err());
    assert!(parse_dsl("scene s\non goal -> goto()").is_err());
    assert!(parse_dsl("scene s\non goal -> goto(a b)").is_err());
}
