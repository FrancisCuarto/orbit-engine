//! A window with the game drawn into a texture and egui on top: Studio shows the texture in its
//! scene view, an exported game over the whole window.

use std::sync::Arc;

use motor_core::World;
use motor_render::{Camera, MotorRenderer};
use winit::dpi::PhysicalSize;
use winit::event::WindowEvent;
use winit::window::Window;

pub struct Screen {
    pub window: Arc<Window>,
    /// Draws the worlds (its assets folder and highlight are the caller's to set).
    pub renderer: MotorRenderer,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    surface_config: wgpu::SurfaceConfiguration,
    egui_state: egui_winit::State,
    egui_renderer: egui_wgpu::Renderer,
    viewport_view: wgpu::TextureView,
    viewport_tex_id: egui::TextureId,
    viewport_size: [u32; 2],
}

impl Screen {
    /// Opens the graphics card for `window`.
    pub fn open(window: Arc<Window>) -> Result<Screen, String> {
        pollster::block_on(open_screen(window))
    }

    pub fn egui_ctx(&self) -> &egui::Context {
        self.egui_state.egui_ctx()
    }

    /// Passes a window event to egui, which may keep it for itself.
    pub fn on_window_event(&mut self, event: &WindowEvent) -> egui_winit::EventResponse {
        self.egui_state.on_window_event(&self.window, event)
    }

    pub fn resize(&mut self, size: PhysicalSize<u32>) {
        if size.width > 0 && size.height > 0 {
            self.surface_config.width = size.width;
            self.surface_config.height = size.height;
            self.surface.configure(&self.device, &self.surface_config);
        }
    }

    /// Draws `world` into the texture that `draw_ui` shows, `size` pixels big.
    pub fn draw_world(&mut self, world: &World, camera: &Camera, size: [u32; 2]) {
        let [width, height] = size.map(|side| side.max(64));
        if self.viewport_size != [width, height] {
            self.viewport_view = create_viewport_texture(&self.device, width, height);
            self.egui_renderer.update_egui_texture_from_wgpu_texture(
                &self.device,
                &self.viewport_view,
                wgpu::FilterMode::Linear,
                self.viewport_tex_id,
            );
            self.viewport_size = [width, height];
        }
        self.renderer
            .render_to_view(world, camera, &self.viewport_view, width, height);
    }

    /// Draws one frame of the window. `ui` gets the texture of `draw_world`.
    pub fn draw_ui(
        &mut self,
        background: egui::Color32,
        mut ui: impl FnMut(&egui::Context, egui::TextureId),
    ) {
        let surface_texture = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(wgpu::SurfaceError::Lost | wgpu::SurfaceError::Outdated) => {
                self.surface.configure(&self.device, &self.surface_config);
                return;
            }
            Err(wgpu::SurfaceError::Timeout) => return,
            Err(err) => {
                eprintln!("Surface error: {err}");
                return;
            }
        };

        let surface_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let raw_input = self.egui_state.take_egui_input(&self.window);
        let egui_ctx = self.egui_state.egui_ctx().clone();

        let viewport_tex_id = self.viewport_tex_id;
        let full_output = egui_ctx.run(raw_input, |ctx| ui(ctx, viewport_tex_id));

        self.egui_state
            .handle_platform_output(&self.window, full_output.platform_output);

        let paint_jobs = egui_ctx.tessellate(full_output.shapes, full_output.pixels_per_point);
        let screen_descriptor = egui_wgpu::ScreenDescriptor {
            size_in_pixels: [self.surface_config.width, self.surface_config.height],
            pixels_per_point: full_output.pixels_per_point,
        };

        for (id, image_delta) in &full_output.textures_delta.set {
            self.egui_renderer
                .update_texture(&self.device, &self.queue, *id, image_delta);
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("egui_encoder"),
            });

        self.egui_renderer.update_buffers(
            &self.device,
            &self.queue,
            &mut encoder,
            &paint_jobs,
            &screen_descriptor,
        );

        {
            let clear = egui::Rgba::from(background);
            let rpass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("egui_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &surface_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(clear.r()),
                            g: f64::from(clear.g()),
                            b: f64::from(clear.b()),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                occlusion_query_set: None,
                timestamp_writes: None,
            });
            let mut rpass = rpass.forget_lifetime();
            self.egui_renderer
                .render(&mut rpass, &paint_jobs, &screen_descriptor);
        }

        for id in &full_output.textures_delta.free {
            self.egui_renderer.free_texture(id);
        }

        self.queue.submit(std::iter::once(encoder.finish()));
        surface_texture.present();
    }
}

/// Opens the graphics card through one of `backends`.
async fn open_gpu(
    window: &Arc<Window>,
    backends: wgpu::Backends,
) -> Result<
    (
        wgpu::Surface<'static>,
        wgpu::Adapter,
        wgpu::Device,
        wgpu::Queue,
    ),
    String,
> {
    let instance = wgpu::Instance::new(&wgpu::InstanceDescriptor {
        backends,
        ..Default::default()
    });
    let surface = instance
        .create_surface(window.clone())
        .map_err(|e| e.to_string())?;
    let mut options = wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        compatible_surface: Some(&surface),
        force_fallback_adapter: false,
    };
    let mut adapter = instance.request_adapter(&options).await;
    if adapter.is_none() {
        options.power_preference = wgpu::PowerPreference::LowPower;
        options.force_fallback_adapter = true;
        adapter = instance.request_adapter(&options).await;
    }
    let adapter = adapter.ok_or("no suitable GPU adapter found")?;
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default(), None)
        .await
        .map_err(|e| e.to_string())?;
    Ok((surface, adapter, device, queue))
}

async fn open_screen(window: Arc<Window>) -> Result<Screen, String> {
    // A broken Vulkan driver must not keep the program from opening: try the other ways too.
    let mut errors = Vec::new();
    let mut opened = None;
    for backends in [
        wgpu::Backends::all(),
        wgpu::Backends::DX12,
        wgpu::Backends::GL,
    ] {
        match open_gpu(&window, backends).await {
            Ok(gpu) => {
                opened = Some(gpu);
                break;
            }
            Err(err) => errors.push(err),
        }
    }
    let (surface, adapter, device, queue) =
        opened.ok_or_else(|| format!("no usable GPU: {}", errors.join("; ")))?;

    let size = window.inner_size();
    let caps = surface.get_capabilities(&adapter);
    let surface_format = caps
        .formats
        .iter()
        .copied()
        .find(|f| f.is_srgb())
        .unwrap_or(caps.formats[0]);

    let surface_config = wgpu::SurfaceConfiguration {
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        format: surface_format,
        width: size.width.max(1),
        height: size.height.max(1),
        present_mode: wgpu::PresentMode::AutoVsync,
        alpha_mode: caps.alpha_modes[0],
        view_formats: vec![],
        desired_maximum_frame_latency: 2,
    };
    surface.configure(&device, &surface_config);

    let egui_ctx = egui::Context::default();

    let egui_state = egui_winit::State::new(
        egui_ctx,
        egui::ViewportId::ROOT,
        &window,
        Some(window.scale_factor() as f32),
        None,
        None,
    );

    let mut egui_renderer = egui_wgpu::Renderer::new(&device, surface_format, None, 1, false);

    let viewport_size = [800, 600];
    let viewport_view = create_viewport_texture(&device, viewport_size[0], viewport_size[1]);
    let viewport_tex_id =
        egui_renderer.register_native_texture(&device, &viewport_view, wgpu::FilterMode::Linear);

    let motor_renderer = MotorRenderer::new(
        device.clone(),
        queue.clone(),
        wgpu::TextureFormat::Rgba8UnormSrgb,
    );

    Ok(Screen {
        window,
        surface,
        device,
        queue,
        surface_config,
        egui_state,
        egui_renderer,
        renderer: motor_renderer,
        viewport_view,
        viewport_tex_id,
        viewport_size,
    })
}

fn create_viewport_texture(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("viewport_texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}
