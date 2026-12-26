use glam::{Vec2, Vec3};
use motor_core::{Entity, SceneConfig, SceneMode, Shape, World};
use motor_render::{Camera, MotorRenderer, RenderError};

fn make_entity(id: &str, pos: Vec3, shape: Shape, color: [f32; 4]) -> Entity {
    let mut e = Entity::new(id, shape, pos);
    e.color = color;
    e
}

#[test]
fn render_offscreen_png_3d_and_2d() {
    let mut renderer = match MotorRenderer::new_headless() {
        Ok(r) => r,
        Err(RenderError::NoAdapter) => {
            eprintln!("Skipping render_offscreen_png_3d_and_2d: no GPU/software adapter found");
            return;
        }
        Err(e) => panic!("Unexpected error creating headless renderer: {e}"),
    };

    // 3D scene with Box and Sphere
    let mut world_3d = World::new();
    world_3d.config = SceneConfig {
        name: "scene3d".to_string(),
        mode: SceneMode::D3,
        bg: [0.1, 0.1, 0.15, 1.0],
        ..Default::default()
    };
    world_3d.entities.push(make_entity(
        "box1",
        Vec3::new(-1.5, 0.0, 0.0),
        Shape::Box {
            size: Vec3::splat(1.5),
        },
        [0.9, 0.3, 0.2, 1.0],
    ));
    world_3d.entities.push(make_entity(
        "sphere1",
        Vec3::new(1.5, 0.5, 0.0),
        Shape::Sphere { radius: 1.0 },
        [0.2, 0.7, 0.9, 1.0],
    ));

    let cam_3d = Camera::default_3d();
    let png_3d = renderer
        .render_offscreen_png(&world_3d, &cam_3d, 160, 120)
        .expect("3D offscreen PNG render should succeed");
    assert!(png_3d.starts_with(b"\x89PNG\r\n\x1a\n"));

    // 2D scene with Rect and Circle (also tests depth buffer resize to 200x100)
    let mut world_2d = World::new();
    world_2d.config = SceneConfig {
        name: "scene2d".to_string(),
        mode: SceneMode::D2,
        bg: [0.05, 0.08, 0.12, 1.0],
        ..Default::default()
    };
    world_2d.entities.push(make_entity(
        "rect1",
        Vec3::new(-1.5, 0.0, 0.0),
        Shape::Rect {
            size: Vec2::new(2.0, 1.2),
        },
        [0.3, 0.9, 0.4, 1.0],
    ));
    world_2d.entities.push(make_entity(
        "circle1",
        Vec3::new(1.5, 0.0, 0.0),
        Shape::Circle { radius: 0.9 },
        [0.95, 0.8, 0.2, 1.0],
    ));

    let cam_2d = Camera::default_2d();
    let png_2d = renderer
        .render_offscreen_png(&world_2d, &cam_2d, 200, 100)
        .expect("2D offscreen PNG render should succeed");
    assert!(png_2d.starts_with(b"\x89PNG\r\n\x1a\n"));

    // Invalid dimensions should return an error
    let err = renderer.render_offscreen_png(&world_2d, &cam_2d, 0, 100);
    assert!(matches!(
        err,
        Err(RenderError::InvalidDimensions {
            width: 0,
            height: 100
        })
    ));

    // Many entities (>64 initial capacity) to exercise dynamic uniform buffer growth
    let mut world_many = World::new();
    for i in 0..80 {
        world_many.entities.push(make_entity(
            &format!("e_{i}"),
            Vec3::new((i % 10) as f32 - 4.5, (i / 10) as f32 - 3.5, 0.0),
            Shape::Box {
                size: Vec3::splat(0.5),
            },
            [0.8, 0.8, 0.8, 1.0],
        ));
    }
    let png_many = renderer
        .render_offscreen_png(&world_many, &cam_3d, 128, 128)
        .expect("many-entity render should succeed");
    assert!(png_many.starts_with(b"\x89PNG\r\n\x1a\n"));
}

// ---------------------------------------------------------------------------
// Sprites
// ---------------------------------------------------------------------------

fn headless() -> Option<MotorRenderer> {
    match MotorRenderer::new_headless() {
        Ok(r) => Some(r),
        Err(RenderError::NoAdapter) => {
            eprintln!("Skipping sprite test: no GPU/software adapter found");
            None
        }
        Err(e) => panic!("Unexpected error creating headless renderer: {e}"),
    }
}

/// A fresh, empty directory for one test.
fn temp_assets(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("aif-render-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_png(path: &std::path::Path, w: u32, h: u32, rgba: [u8; 4]) {
    let img = image::RgbaImage::from_pixel(w, h, image::Rgba(rgba));
    img.save(path).unwrap();
}

fn center_pixel(png: &[u8]) -> [u8; 4] {
    let img = image::load_from_memory(png).unwrap().to_rgba8();
    img.get_pixel(img.width() / 2, img.height() / 2).0
}

fn sprite_world(img: Option<&str>, color: &str) -> World {
    let img = img.map(|f| format!(" img({f})")).unwrap_or_default();
    motor_core::parse_dsl(&format!(
        "scene s mode=2d bg=#000000\ne a @rect(4,4) at(0,0) col({color}){img}"
    ))
    .unwrap()
}

fn render_center(r: &mut MotorRenderer, w: &World) -> [u8; 4] {
    center_pixel(
        &r.render_offscreen_png(w, &Camera::default_2d(), 64, 64)
            .unwrap(),
    )
}

fn close(a: [u8; 4], b: [u8; 3]) -> bool {
    a.iter()
        .zip(b)
        .all(|(x, y)| (*x as i32 - y as i32).abs() <= 3)
}

fn bump_mtime(path: &std::path::Path) {
    let f = std::fs::File::options().write(true).open(path).unwrap();
    f.set_modified(std::time::SystemTime::now() + std::time::Duration::from_secs(2))
        .unwrap();
}

#[test]
fn sprite_pixels_replace_shape_color() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("replace");
    write_png(&dir.join("red.png"), 4, 4, [255, 0, 0, 255]);
    r.set_assets_dir(Some(dir));
    let px = render_center(&mut r, &sprite_world(Some("red.png"), "#00ff00"));
    assert!(close(px, [255, 0, 0]), "{px:?}");
    assert!(r.missing_assets().is_empty());
}

#[test]
fn missing_sprite_falls_back_to_color_and_is_reported() {
    let Some(mut r) = headless() else { return };
    r.set_assets_dir(Some(temp_assets("missing")));
    let px = render_center(&mut r, &sprite_world(Some("nope.png"), "#00ff00"));
    assert!(close(px, [0, 255, 0]), "{px:?}");
    assert_eq!(r.missing_assets(), vec!["nope.png".to_string()]);
}

#[test]
fn transparent_sprite_pixels_show_background() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("transparent");
    write_png(&dir.join("clear.png"), 4, 4, [255, 255, 255, 0]);
    r.set_assets_dir(Some(dir));
    let px = render_center(&mut r, &sprite_world(Some("clear.png"), "#00ff00"));
    assert!(close(px, [0, 0, 0]), "{px:?}");
}

#[test]
fn sprite_follows_file_changes_and_deletion() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("changes");
    let file = dir.join("x.png");
    write_png(&file, 4, 4, [255, 0, 0, 255]);
    r.set_assets_dir(Some(dir));
    let w = sprite_world(Some("x.png"), "#00ff00");
    assert!(close(render_center(&mut r, &w), [255, 0, 0]));

    write_png(&file, 4, 4, [0, 0, 255, 255]);
    bump_mtime(&file);
    r.refresh_assets();
    let px = render_center(&mut r, &w);
    assert!(close(px, [0, 0, 255]), "after edit: {px:?}");

    std::fs::remove_file(&file).unwrap();
    r.refresh_assets();
    let px = render_center(&mut r, &w);
    assert!(close(px, [0, 255, 0]), "after delete: {px:?}");
    assert_eq!(r.missing_assets(), vec!["x.png".to_string()]);
}

#[test]
fn switching_assets_dir_reloads_textures() {
    let Some(mut r) = headless() else { return };
    let (a, b) = (temp_assets("dir-a"), temp_assets("dir-b"));
    write_png(&a.join("x.png"), 4, 4, [255, 0, 0, 255]);
    write_png(&b.join("x.png"), 4, 4, [0, 0, 255, 255]);
    let w = sprite_world(Some("x.png"), "#00ff00");
    r.set_assets_dir(Some(a));
    assert!(close(render_center(&mut r, &w), [255, 0, 0]));
    r.set_assets_dir(Some(b));
    let px = render_center(&mut r, &w);
    assert!(close(px, [0, 0, 255]), "{px:?}");
}

#[test]
fn highlight_lightens_selected_entity() {
    let Some(mut r) = headless() else { return };
    let w = sprite_world(None, "#000000");
    assert!(render_center(&mut r, &w)[0] < 10);
    r.set_highlight(Some("a"));
    let px = render_center(&mut r, &w);
    assert!(px[0] > 100, "{px:?}");
    r.set_highlight(None);
    assert!(render_center(&mut r, &w)[0] < 10);
}

fn pixel_at(png: &[u8], x: u32, y: u32) -> [u8; 4] {
    image::load_from_memory(png)
        .unwrap()
        .to_rgba8()
        .get_pixel(x, y)
        .0
}

#[test]
fn tiled_images_repeat_once_per_unit() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("tile");
    // Left half red, right half blue.
    let mut img = image::RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
    img.put_pixel(1, 0, image::Rgba([0, 0, 255, 255]));
    img.save(dir.join("rb.png")).unwrap();
    r.set_assets_dir(Some(dir));
    let cam = Camera::default_2d(); // 10 units tall: 6.4 px per unit at 64 px.
    let stretched = r
        .render_offscreen_png(&sprite_world(Some("rb.png"), "#00ff00"), &cam, 64, 64)
        .unwrap();
    // Stretched once over 4 units, x = 0.08 is already in the right (blue) half.
    assert!(close(pixel_at(&stretched, 32, 32), [0, 0, 255]));
    let tiled = r
        .render_offscreen_png(&sprite_world(Some("rb.png tile"), "#00ff00"), &cam, 64, 64)
        .unwrap();
    // Tiled, unit [0, 1) starts again: red at x = 0.08, blue at x = 0.7.
    assert!(close(pixel_at(&tiled, 32, 32), [255, 0, 0]));
    assert!(close(pixel_at(&tiled, 36, 32), [0, 0, 255]));
}

#[test]
fn parallax_layers_follow_the_camera() {
    let Some(mut r) = headless() else { return };
    let dir = temp_assets("parallax");
    write_png(&dir.join("red.png"), 4, 4, [255, 0, 0, 255]);
    r.set_assets_dir(Some(dir));
    let mut cam = Camera::default_2d();
    cam.pan = glam::Vec2::new(10.0, 0.0);
    let render = |r: &mut MotorRenderer, img: &str| {
        center_pixel(
            &r.render_offscreen_png(&sprite_world(Some(img), "#00ff00"), &cam, 64, 64)
                .unwrap(),
        )
    };
    // A normal layer at x = 0 is off screen; one with parallax=0 stays with the camera.
    assert!(close(render(&mut r, "red.png"), [0, 0, 0]));
    assert!(close(render(&mut r, "red.png parallax=0"), [255, 0, 0]));
}
