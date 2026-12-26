//! 3D models (`mdl(...)`): fitting to the shape, drawing, and falling back when missing.

use glam::Vec3;
use motor_core::{ModelFit, Shape, World};
use motor_render::models::fit_matrix;
use motor_render::{Camera, MotorRenderer, RenderError};

fn approx(a: Vec3, b: Vec3) -> bool {
    (a - b).abs().max_element() < 1e-4
}

#[test]
fn contain_scales_uniformly_and_centers_on_the_shape() {
    // Model spans x 0..2, y 0..1, z 0..1 (center (1, 0.5, 0.5)); shape is a 4x4x4 box.
    let m = fit_matrix(
        ModelFit::Contain,
        &Shape::Box {
            size: Vec3::splat(4.0),
        },
        Vec3::ZERO,
        Vec3::new(2.0, 1.0, 1.0),
    );
    // Uniform scale 2 (limited by x), model center moved to the origin.
    assert!(approx(
        m.transform_point3(Vec3::new(1.0, 0.5, 0.5)),
        Vec3::ZERO
    ));
    assert!(approx(
        m.transform_point3(Vec3::new(2.0, 1.0, 1.0)),
        Vec3::new(2.0, 1.0, 1.0)
    ));
}

#[test]
fn stretch_fills_every_axis() {
    let m = fit_matrix(
        ModelFit::Stretch,
        &Shape::Box {
            size: Vec3::new(4.0, 2.0, 6.0),
        },
        Vec3::ZERO,
        Vec3::new(2.0, 1.0, 1.0),
    );
    assert!(approx(
        m.transform_point3(Vec3::new(2.0, 1.0, 1.0)),
        Vec3::new(2.0, 1.0, 3.0)
    ));
}

#[test]
fn none_keeps_size_and_origin_and_spheres_use_their_diameter() {
    let m = fit_matrix(
        ModelFit::None,
        &Shape::Sphere { radius: 3.0 },
        Vec3::ZERO,
        Vec3::ONE,
    );
    assert!(approx(m.transform_point3(Vec3::ONE), Vec3::ONE));
    let m = fit_matrix(
        ModelFit::Contain,
        &Shape::Sphere { radius: 1.0 },
        Vec3::splat(-0.5),
        Vec3::splat(0.5),
    );
    assert!(approx(m.transform_point3(Vec3::splat(0.5)), Vec3::ONE));
    // A flat model (zero depth) does not divide by zero.
    let m = fit_matrix(
        ModelFit::Contain,
        &Shape::Box {
            size: Vec3::splat(2.0),
        },
        Vec3::new(-0.5, -0.5, 0.0),
        Vec3::new(0.5, 0.5, 0.0),
    );
    assert!(m.is_finite());
    assert!(approx(
        m.transform_point3(Vec3::new(0.5, 0.5, 0.0)),
        Vec3::new(1.0, 1.0, 0.0)
    ));
}

// ---------------------------------------------------------------------------

fn headless() -> Option<MotorRenderer> {
    match MotorRenderer::new_headless() {
        Ok(r) => Some(r),
        Err(RenderError::NoAdapter) => {
            eprintln!("Skipping model test: no GPU/software adapter found");
            None
        }
        Err(e) => panic!("Unexpected error creating headless renderer: {e}"),
    }
}

fn temp_assets(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("orbit-model-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A GLB with one 1x1 square facing +z. `color` is the base color factor; `texture` an
/// optional embedded PNG used as base color texture.
fn square_glb(color: [f32; 4], texture: Option<Vec<u8>>) -> Vec<u8> {
    let pos: [[f32; 3]; 4] = [
        [-0.5, -0.5, 0.0],
        [0.5, -0.5, 0.0],
        [0.5, 0.5, 0.0],
        [-0.5, 0.5, 0.0],
    ];
    let mut bin = Vec::new();
    for p in pos {
        p.iter().for_each(|f| bin.extend(f.to_le_bytes()));
    }
    for _ in 0..4 {
        [0.0f32, 0.0, 1.0]
            .iter()
            .for_each(|f| bin.extend(f.to_le_bytes()));
    }
    for uv in [[0.0f32, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]] {
        uv.iter().for_each(|f| bin.extend(f.to_le_bytes()));
    }
    for i in [0u16, 1, 2, 0, 2, 3] {
        bin.extend(i.to_le_bytes());
    }
    let mut views = vec![
        r#"{"buffer":0,"byteOffset":0,"byteLength":48}"#.to_string(),
        r#"{"buffer":0,"byteOffset":48,"byteLength":48}"#.to_string(),
        r#"{"buffer":0,"byteOffset":96,"byteLength":32}"#.to_string(),
        r#"{"buffer":0,"byteOffset":128,"byteLength":12}"#.to_string(),
    ];
    let mut images = String::new();
    let mut tex_ref = String::new();
    if let Some(png) = texture {
        while bin.len() % 4 != 0 {
            bin.push(0);
        }
        views.push(format!(
            r#"{{"buffer":0,"byteOffset":{},"byteLength":{}}}"#,
            bin.len(),
            png.len()
        ));
        bin.extend(&png);
        images = r#","images":[{"bufferView":4,"mimeType":"image/png"}],"textures":[{"source":0}]"#
            .into();
        tex_ref = r#","baseColorTexture":{"index":0}"#.into();
    }
    while bin.len() % 4 != 0 {
        bin.push(0);
    }
    let json = format!(
        r#"{{"asset":{{"version":"2.0"}},"buffers":[{{"byteLength":{}}}],"bufferViews":[{}],
"accessors":[
{{"bufferView":0,"componentType":5126,"count":4,"type":"VEC3","min":[-0.5,-0.5,0],"max":[0.5,0.5,0]}},
{{"bufferView":1,"componentType":5126,"count":4,"type":"VEC3"}},
{{"bufferView":2,"componentType":5126,"count":4,"type":"VEC2"}},
{{"bufferView":3,"componentType":5123,"count":6,"type":"SCALAR"}}],
"materials":[{{"pbrMetallicRoughness":{{"baseColorFactor":[{},{},{},{}]{tex_ref}}}}}],
"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"NORMAL":1,"TEXCOORD_0":2}},"indices":3,"material":0}}]}}],
"nodes":[{{"mesh":0}}],"scenes":[{{"nodes":[0]}}],"scene":0{images}}}"#,
        bin.len(),
        views.join(","),
        color[0],
        color[1],
        color[2],
        color[3],
    );
    let mut json = json.into_bytes();
    while json.len() % 4 != 0 {
        json.push(b' ');
    }
    let mut out = Vec::new();
    out.extend(b"glTF");
    out.extend(2u32.to_le_bytes());
    out.extend(((12 + 8 + json.len() + 8 + bin.len()) as u32).to_le_bytes());
    out.extend((json.len() as u32).to_le_bytes());
    out.extend(b"JSON");
    out.extend(&json);
    out.extend((bin.len() as u32).to_le_bytes());
    out.extend(b"BIN\0");
    out.extend(&bin);
    out
}

fn png_bytes(rgba: [u8; 4]) -> Vec<u8> {
    let img = image::RgbaImage::from_pixel(2, 2, image::Rgba(rgba));
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).unwrap();
    out.into_inner()
}

fn world(extra: &str) -> World {
    motor_core::parse_dsl(&format!(
        "scene s mode=2d bg=#000000\ne a @rect(4,4) at(0,0) col(#00ff00){extra}"
    ))
    .unwrap()
}

fn center(r: &mut MotorRenderer, w: &World) -> [u8; 4] {
    let png = r
        .render_offscreen_png(w, &Camera::default_2d(), 64, 64)
        .unwrap();
    let img = image::load_from_memory(&png).unwrap().to_rgba8();
    img.get_pixel(32, 32).0
}

fn close(a: [u8; 4], b: [u8; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (*x as i32 - y as i32).abs() <= 3)
}

#[test]
fn model_is_drawn_with_its_material_color() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("color");
    std::fs::write(dir.join("rojo.glb"), square_glb([1.0, 0.0, 0.0, 1.0], None)).unwrap();
    r.set_assets_dir(Some(dir));
    let px = center(&mut r, &world(" mdl(rojo.glb)"));
    assert!(close(px, [255, 0, 0]), "{px:?}");
    assert!(r.missing_assets().is_empty());
}

#[test]
fn model_texture_is_multiplied_by_its_color() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("texture");
    let glb = square_glb([1.0, 1.0, 1.0, 1.0], Some(png_bytes([0, 0, 255, 255])));
    std::fs::write(dir.join("azul.glb"), glb).unwrap();
    r.set_assets_dir(Some(dir));
    let px = center(&mut r, &world(" mdl(azul.glb)"));
    assert!(close(px, [0, 0, 255]), "{px:?}");
}

#[test]
fn model_wins_over_image_when_both_are_set() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("both");
    std::fs::write(dir.join("rojo.glb"), square_glb([1.0, 0.0, 0.0, 1.0], None)).unwrap();
    std::fs::write(dir.join("azul.png"), png_bytes([0, 0, 255, 255])).unwrap();
    r.set_assets_dir(Some(dir));
    let px = center(&mut r, &world(" img(azul.png) mdl(rojo.glb)"));
    assert!(close(px, [255, 0, 0]), "{px:?}");
}

#[test]
fn missing_or_broken_models_fall_back_to_the_shape_and_are_reported() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("missing");
    std::fs::write(dir.join("roto.glb"), b"not a model").unwrap();
    r.set_assets_dir(Some(dir));
    let px = center(&mut r, &world(" mdl(nada.glb)"));
    assert!(close(px, [0, 255, 0]), "{px:?}");
    assert_eq!(r.missing_assets(), vec!["nada.glb".to_string()]);
    let px = center(&mut r, &world(" mdl(roto.glb)"));
    assert!(close(px, [0, 255, 0]), "{px:?}");
    assert_eq!(r.missing_assets(), vec!["roto.glb".to_string()]);
}

#[test]
fn model_follows_file_changes() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("reload");
    let path = dir.join("m.glb");
    std::fs::write(&path, square_glb([1.0, 0.0, 0.0, 1.0], None)).unwrap();
    r.set_assets_dir(Some(dir));
    let w = world(" mdl(m.glb)");
    assert!(close(center(&mut r, &w), [255, 0, 0]));
    std::fs::write(&path, square_glb([0.0, 0.0, 1.0, 1.0], None)).unwrap();
    let f = std::fs::File::options().write(true).open(&path).unwrap();
    f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(2))
        .unwrap();
    r.refresh_assets();
    assert!(close(center(&mut r, &w), [0, 0, 255]));
}

#[test]
fn models_example_draws_every_model() {
    let Some(mut r) = headless() else { return };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/modelos");
    let text = std::fs::read_to_string(dir.join("escena.dsl")).unwrap();
    let w = motor_core::parse_dsl(&text).unwrap();
    r.set_assets_dir(Some(dir.join("assets")));
    r.render_offscreen_png(&w, &Camera::for_mode(w.config.mode), 320, 180)
        .unwrap();
    assert!(r.missing_assets().is_empty(), "{:?}", r.missing_assets());
}

#[test]
fn model_blinks_while_invulnerable() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("blink");
    std::fs::write(dir.join("rojo.glb"), square_glb([1.0, 0.0, 0.0, 1.0], None)).unwrap();
    r.set_assets_dir(Some(dir));
    let mut w = motor_core::parse_dsl(
        "scene s mode=2d bg=#000000\ne a @rect(2,2) at(0,0) col(#00ff00) mdl(rojo.glb) +hp(3)",
    )
    .unwrap();
    // invuln = 0 -> drawn (red).
    assert!(close(center(&mut r, &w), [255, 0, 0]));
    // invuln = 4 -> (4 / 4) % 2 == 1 -> blink_hidden == true -> background (black).
    w.get_entity_mut("a").unwrap().hp.as_mut().unwrap().invuln = 4;
    assert!(close(center(&mut r, &w), [0, 0, 0]));
}

#[test]
fn faro_astral_scenes_render_without_missing_assets() {
    let Some(mut r) = headless() else { return };
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/faro_astral");
    let src = motor_core::project::DirSource::open(&dir).expect("examples/faro_astral opens");
    r.set_assets_dir(Some(dir.join("assets")));

    for scene in ["title", "isla1", "isla2", "isla3"] {
        let world = motor_core::project::SceneSource::load(&src, scene)
            .unwrap_or_else(|e| panic!("{scene}: {e}"));
        let mut cam = Camera::for_mode(world.config.mode);
        let mut gc = motor_render::GameCamera::default();
        assert!(
            gc.update(&world, &mut cam, 16.0 / 10.0, 1.0 / 60.0),
            "{scene} has an active 3D camera"
        );
        let png = r.render_offscreen_png(&world, &cam, 320, 200).unwrap();
        assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "{scene} valid PNG");
        assert!(
            r.missing_assets().is_empty(),
            "{scene} missing assets: {:?}",
            r.missing_assets()
        );
    }
}
