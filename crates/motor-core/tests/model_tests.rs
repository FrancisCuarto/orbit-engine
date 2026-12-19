//! 3D models (`mdl(...)`): DSL, patches, element copies, probes and GLB asset info.

use std::path::Path;

use motor_core::assets::{glb_info, list_assets, validate_model_path, AssetKind};
use motor_core::{
    apply_patch, format_model, get_entity_state, parse_dsl, serialize_dsl, ModelFit, ModelRef,
};

#[test]
fn mdl_parses_serializes_and_round_trips() {
    let src = "scene t mode=3d
e casa @box(2,1.5,1.2) at(0,0.75,0) img(casa.png) mdl(casa.glb) +static +col
e arbol @box(1,3,1) at(4,1.5,0) mdl(plantas/arbol.glb fit=stretch)
e farol @box(0.4,2,0.4) at(-3,1,0) mdl(farol.glb fit=none)";
    let w = parse_dsl(src).unwrap();
    let casa = w.get_entity("casa").unwrap();
    assert_eq!(
        casa.model,
        Some(ModelRef {
            file: "casa.glb".into(),
            fit: ModelFit::Contain
        })
    );
    assert_eq!(
        w.get_entity("arbol").unwrap().model.as_ref().unwrap().fit,
        ModelFit::Stretch
    );
    assert_eq!(
        w.get_entity("farol").unwrap().model.as_ref().unwrap().fit,
        ModelFit::None
    );
    let out = serialize_dsl(&w);
    // Canonical order: after img(...); the default fit is not written.
    assert!(out
        .contains("e casa @box(2,1.5,1.2) at(0,0.75,0) img(casa.png) mdl(casa.glb) +static +col"));
    assert!(out.contains("mdl(plantas/arbol.glb fit=stretch)"));
    assert!(out.contains("mdl(farol.glb fit=none)"));
    assert_eq!(serialize_dsl(&parse_dsl(&out).unwrap()), out);
}

#[test]
fn format_model_omits_the_default_fit() {
    let m = ModelRef {
        file: "a.glb".into(),
        fit: ModelFit::Contain,
    };
    assert_eq!(format_model(&m), "mdl(a.glb)");
    let m = ModelRef {
        fit: ModelFit::Stretch,
        ..m
    };
    assert_eq!(format_model(&m), "mdl(a.glb fit=stretch)");
}

#[test]
fn bad_model_paths_and_options_are_rejected() {
    for bad in [
        "e a @box(1,1,1) at(0,0,0) mdl(a.png)",
        "e a @box(1,1,1) at(0,0,0) mdl(../a.glb)",
        "e a @box(1,1,1) at(0,0,0) mdl()",
        "e a @box(1,1,1) at(0,0,0) mdl(a.glb fit=big)",
        "e a @box(1,1,1) at(0,0,0) mdl(a.glb frames=2)",
        "e a @box(1,1,1) at(0,0,0) img(a.glb)",
    ] {
        assert!(parse_dsl(&format!("scene t\n{bad}")).is_err(), "{bad}");
    }
    assert!(validate_model_path("Barco.GLB").is_ok());
    assert!(validate_model_path("a.gltf").is_err());
}

#[test]
fn patches_set_and_remove_a_model_atomically() {
    let mut w = parse_dsl("scene t\ne a @box(1,1,1) at(0,0,0)").unwrap();
    apply_patch(&mut w, "p a mdl(barco.glb fit=stretch)").unwrap();
    assert_eq!(
        w.get_entity("a").unwrap().model.as_ref().unwrap().file,
        "barco.glb"
    );
    let before = w.clone();
    assert!(apply_patch(&mut w, "p a -mdl\np a mdl(../x.glb)").is_err());
    assert_eq!(w, before, "a failing line leaves the world untouched");
    apply_patch(&mut w, "p a -mdl").unwrap();
    assert_eq!(w.get_entity("a").unwrap().model, None);
}

#[test]
fn copies_override_their_elements_model() {
    let src = "scene t
def casa @box(2,2,2) mdl(casa.glb) +static +col
e c1 :casa at(0,1,0)
e c2 :casa at(4,1,0) mdl(casa_roja.glb)
e c3 :casa at(8,1,0) -mdl";
    let mut w = parse_dsl(src).unwrap();
    assert_eq!(
        w.get_entity("c1").unwrap().model.as_ref().unwrap().file,
        "casa.glb"
    );
    let out = serialize_dsl(&w);
    assert!(out.contains("def casa @box(2,2,2) mdl(casa.glb) +static +col"));
    assert!(out.contains("e c1 :casa at(0,1,0)\n"));
    assert!(out.contains("e c2 :casa at(4,1,0) mdl(casa_roja.glb)"));
    assert!(out.contains("e c3 :casa at(8,1,0) -mdl"));
    assert_eq!(serialize_dsl(&parse_dsl(&out).unwrap()), out);

    // Replacing the element keeps each copy's own model choice.
    apply_patch(&mut w, "def casa @box(2,2,2) mdl(casa2.glb) +static +col").unwrap();
    let file = |id: &str| {
        w.get_entity(id)
            .unwrap()
            .model
            .as_ref()
            .map(|m| m.file.clone())
    };
    assert_eq!(file("c1").as_deref(), Some("casa2.glb"));
    assert_eq!(file("c2").as_deref(), Some("casa_roja.glb"));
    assert_eq!(file("c3"), None);
}

#[test]
fn probes_mention_the_model() {
    let w = parse_dsl("scene t\ne a @box(1,1,1) at(0,0,0) mdl(barco.glb)").unwrap();
    assert!(get_entity_state(&w, "a")
        .unwrap()
        .contains(" mdl=barco.glb"));
}

/// A minimal valid GLB: one buffer with a triangle, two nodes using the same mesh, one
/// translated by (10,0,0), one animation entry.
pub fn tiny_glb(generator: &str) -> Vec<u8> {
    let positions: [f32; 9] = [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.5];
    let bin: Vec<u8> = positions.iter().flat_map(|f| f.to_le_bytes()).collect();
    let json = format!(
        r#"{{"asset":{{"version":"2.0","generator":"{generator}"}},
"buffers":[{{"byteLength":36}}],
"bufferViews":[{{"buffer":0,"byteLength":36}}],
"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[1,2,0.5]}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],
"nodes":[{{"mesh":0}},{{"mesh":0,"translation":[10,0,0]}}],
"scenes":[{{"nodes":[0,1]}}],"scene":0,
"animations":[{{"channels":[],"samplers":[]}}]}}"#
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let total = 12 + 8 + json.len() + 8 + bin.len();
    let mut out = Vec::new();
    out.extend_from_slice(b"glTF");
    out.extend_from_slice(&2u32.to_le_bytes());
    out.extend_from_slice(&(total as u32).to_le_bytes());
    out.extend_from_slice(&(json.len() as u32).to_le_bytes());
    out.extend_from_slice(b"JSON");
    out.extend_from_slice(&json);
    out.extend_from_slice(&(bin.len() as u32).to_le_bytes());
    out.extend_from_slice(b"BIN\0");
    out.extend_from_slice(&bin);
    out
}

#[test]
fn glb_info_reads_meshes_clips_and_size_without_decoding() {
    let info = glb_info(&tiny_glb("sculta-core 0.4.7")).unwrap();
    assert_eq!(info.meshes, 1);
    assert_eq!(info.animations, 1);
    // Node 1 is moved 10 units along x: the scene spans x 0..11, y 0..2, z 0..0.5.
    let s = info.size;
    assert!(
        (s[0] - 11.0).abs() < 1e-5 && (s[1] - 2.0).abs() < 1e-5 && (s[2] - 0.5).abs() < 1e-5,
        "{s:?}"
    );
    assert_eq!(info.generator, "sculta-core 0.4.7");
    assert!(glb_info(b"not a glb").is_none());
    assert!(glb_info(&tiny_glb("x")[..30]).is_none());
}

#[test]
fn list_assets_finds_images_and_models() {
    let dir = tempdir("list_assets");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::write(dir.join("sub/barco.glb"), tiny_glb("Blender")).unwrap();
    std::fs::write(dir.join("roto.glb"), b"nope").unwrap();
    // 1x1 PNG header is enough for the image listing.
    let mut png = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 13];
    png.extend_from_slice(b"IHDR");
    png.extend_from_slice(&1u32.to_be_bytes());
    png.extend_from_slice(&1u32.to_be_bytes());
    std::fs::write(dir.join("a.png"), png).unwrap();
    std::fs::write(dir.join("notas.txt"), b"x").unwrap();

    let list = list_assets(&dir);
    let names: Vec<_> = list.iter().map(|a| a.file.as_str()).collect();
    assert_eq!(names, ["a.png", "roto.glb", "sub/barco.glb"]);
    assert_eq!(list[0].kind, AssetKind::Image);
    assert!(list[0].is_valid());
    assert_eq!(list[1].kind, AssetKind::Model);
    assert!(!list[1].is_valid(), "a broken GLB is listed but not valid");
    assert_eq!(list[2].model.as_ref().unwrap().meshes, 1);
    assert!(list[2].is_valid());
}

fn tempdir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("motor_core_{name}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert!(Path::new(&dir).exists());
    dir
}
