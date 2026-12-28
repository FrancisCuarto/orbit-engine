#[path = "../../motor-render/tests/common/mod.rs"]
mod common;

use common::headless;
use egui::{Id, LayerId, Order, Pos2, RawInput, Rect};
use motor_core::parse_dsl;
use motor_player::{hud, ui};
use motor_render::Camera;

fn pixel_at(pixels: &[u8], width: u32, x: u32, y: u32) -> [u8; 4] {
    let idx = ((y * width + x) * 4) as usize;
    [
        pixels[idx],
        pixels[idx + 1],
        pixels[idx + 2],
        pixels[idx + 3],
    ]
}

fn close(a: [u8; 4], b: [u8; 3]) -> bool {
    a[..3]
        .iter()
        .zip(b)
        .all(|(x, y)| (*x as i32 - y as i32).abs() <= 4)
}

#[test]
fn draws_the_interface_over_the_game() {
    let Some(mut renderer) = headless() else {
        return;
    };

    let world = parse_dsl(
        "scene s mode=2d bg=#00ff00\n\
         var energy=50 max=100\n\
         ui meter bar(energy) top-left w=200 size=20 col(#ff4d6d)\n\
         ui play button(OK) bottom-left w=200 col(#2f5fd0) -> restart\n\
         ui title text(Hello) top-right\n\
         e box @rect(1,1) at(0,0) col(#808080)",
    )
    .unwrap();

    let width: u32 = 640;
    let height: u32 = 360;
    let format = wgpu::TextureFormat::Rgba8UnormSrgb;

    let texture = renderer.device().create_texture(&wgpu::TextureDescriptor {
        label: Some("ui_render_test_target"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let target_view = texture.create_view(&wgpu::TextureViewDescriptor::default());

    renderer.render_to_view(&world, &Camera::default_2d(), &target_view, width, height);

    let view = Rect::from_min_size(Pos2::ZERO, egui::vec2(width as f32, height as f32));
    let ctx = egui::Context::default();
    ctx.set_fonts(hud::fonts());
    let mut rects = Vec::new();
    let full_output = ctx.run(
        RawInput {
            screen_rect: Some(view),
            ..Default::default()
        },
        |ctx| {
            let painter = ctx.layer_painter(LayerId::new(Order::Foreground, Id::new("game_ui")));
            rects = ui::place(&painter, view, &world, &world.ui);
            ui::draw(&painter, view, &world, &world.ui, &rects, None);
        },
    );
    assert_eq!(rects.len(), 3);

    let paint_jobs = ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
    let mut egui_renderer = egui_wgpu::Renderer::new(renderer.device(), format, None, 1, false);
    for (id, delta) in &full_output.textures_delta.set {
        egui_renderer.update_texture(renderer.device(), renderer.queue(), *id, delta);
    }

    let screen_descriptor = egui_wgpu::ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: full_output.pixels_per_point,
    };

    let unpadded_bytes_per_row = width * 4;
    let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
    let staging = renderer.device().create_buffer(&wgpu::BufferDescriptor {
        label: Some("ui_render_test_staging"),
        size: (padded_bytes_per_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = renderer
        .device()
        .create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("ui_render_test_encoder"),
        });
    egui_renderer.update_buffers(
        renderer.device(),
        renderer.queue(),
        &mut encoder,
        &paint_jobs,
        &screen_descriptor,
    );
    {
        let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("ui_render_test_pass"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target_view,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            occlusion_query_set: None,
            timestamp_writes: None,
        });
        let mut rpass = rpass.forget_lifetime();
        egui_renderer.render(&mut rpass, &paint_jobs, &screen_descriptor);
    }
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo {
            texture: &texture,
            mip_level: 0,
            origin: wgpu::Origin3d::ZERO,
            aspect: wgpu::TextureAspect::All,
        },
        wgpu::TexelCopyBufferInfo {
            buffer: &staging,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_bytes_per_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
    );
    renderer.queue().submit(Some(encoder.finish()));

    for id in &full_output.textures_delta.free {
        egui_renderer.free_texture(id);
    }

    let slice = staging.slice(..);
    let (tx, rx) = std::sync::mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |res| {
        let _ = tx.send(res);
    });
    renderer.device().poll(wgpu::Maintain::Wait);
    rx.recv()
        .expect("map_async callback dropped")
        .expect("staging buffer map failed");

    let mapped = slice.get_mapped_range();
    let mut pixels = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
    for row in 0..height as usize {
        let start = row * padded_bytes_per_row as usize;
        let end = start + unpadded_bytes_per_row as usize;
        pixels.extend_from_slice(&mapped[start..end]);
    }
    drop(mapped);
    staging.unmap();

    let bar_rect = rects[0];
    let filled = pixel_at(
        &pixels,
        width,
        (bar_rect.left() + bar_rect.width() * 0.25) as u32,
        bar_rect.center().y as u32,
    );
    let empty = pixel_at(
        &pixels,
        width,
        (bar_rect.left() + bar_rect.width() * 0.75) as u32,
        bar_rect.center().y as u32,
    );
    let bar_color = [0xff, 0x4d, 0x6d];
    assert!(
        close(filled, bar_color),
        "filled bar pixel {filled:?} should match {bar_color:?}"
    );
    assert!(
        !close(empty, bar_color),
        "empty bar pixel {empty:?} should not match {bar_color:?}"
    );

    let button_rect = rects[1];
    let button_pixel = pixel_at(
        &pixels,
        width,
        (button_rect.left() + 15.0) as u32,
        button_rect.center().y as u32,
    );
    let button_color = [0x2f, 0x5f, 0xd0];
    assert!(
        close(button_pixel, button_color),
        "button pixel {button_pixel:?} should match {button_color:?}"
    );

    let corner = pixel_at(&pixels, width, width - 4, height - 4);
    let scene_bg = [0x00, 0xff, 0x00];
    assert!(
        close(corner, scene_bg),
        "far corner pixel {corner:?} should match scene background {scene_bg:?}"
    );
}
