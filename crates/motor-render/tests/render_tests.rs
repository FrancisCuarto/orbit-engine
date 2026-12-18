use glam::{Vec2, Vec3};
use motor_core::{Entity, PhysicsBody, SceneConfig, SceneMode, Shape, Transform, World};
use motor_render::{Camera, MotorRenderer, RenderError};

fn make_entity(id: &str, pos: Vec3, shape: Shape, color: [f32; 4]) -> Entity {
    Entity {
        id: id.to_string(),
        transform: Transform {
            pos,
            rot: Vec3::ZERO,
            scale: Vec3::ONE,
        },
        shape,
        color,
        spawn: pos,
        physics: PhysicsBody::default(),
        patrol: None,
        controller: None,
        tags: Vec::new(),
    }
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
