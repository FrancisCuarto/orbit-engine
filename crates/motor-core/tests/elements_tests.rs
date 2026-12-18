//! Sprites (`img(...)`), reusable elements (`def`) and linked copies (`e <id> :<name>`).

use std::path::{Path, PathBuf};

use motor_core::assets::validate_asset_path;
use motor_core::feedback::assets_dir;
use motor_core::{apply_patch, format_sprite, parse_dsl, serialize_dsl, Sprite};

#[test]
fn img_parses_serializes_and_patches() {
    let mut w =
        parse_dsl("scene t mode=2d\ne a @rect(1,2) at(0,0) img(heroe.png frames=4)").unwrap();
    let s = w.get_entity("a").unwrap().sprite.clone().unwrap();
    assert_eq!((s.file.as_str(), s.frames, s.fps), ("heroe.png", 4, 8.0));
    assert!(serialize_dsl(&w).contains("e a @rect(1,2) at(0,0) img(heroe.png frames=4)"));
    apply_patch(&mut w, "p a img(sub/bat.png frames=2 fps=12)").unwrap();
    assert!(serialize_dsl(&w).contains("img(sub/bat.png frames=2 fps=12)"));
    apply_patch(&mut w, "p a -img").unwrap();
    assert!(w.get_entity("a").unwrap().sprite.is_none());
    assert_eq!(
        format_sprite(&Sprite {
            file: "x.png".into(),
            frames: 1,
            fps: 30.0
        }),
        "img(x.png)"
    );
}

#[test]
fn bad_img_paths_are_rejected() {
    for bad in [
        "img(../x.png)",
        "img(/abs.png)",
        "img(x.jpg)",
        "img(a\\b.png)",
        "img(c:x.png)",
        "img(x.png frames=0)",
        "img(x.png fps=0)",
        "img(x.png wat=1)",
        "img()",
    ] {
        let src = format!("scene t\ne a @rect(1,1) at(0,0) {bad}");
        assert!(parse_dsl(&src).is_err(), "{bad} should fail");
    }
    assert!(validate_asset_path("Sub/X.PNG").is_ok());
}

#[test]
fn assets_dir_is_next_to_scene() {
    assert_eq!(
        assets_dir(Some(Path::new("lv/a.dsl"))),
        PathBuf::from("lv/assets")
    );
    assert_eq!(assets_dir(None), PathBuf::from("./assets"));
}
