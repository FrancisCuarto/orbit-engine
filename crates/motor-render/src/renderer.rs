use std::num::NonZeroU64;
use std::path::PathBuf;

use bytemuck::{Pod, Zeroable};
use glam::{EulerRot, Mat4, Quat, Vec3};
use image::ImageEncoder;
use motor_core::{SceneMode, Shape, World};
use thiserror::Error;
use wgpu::util::DeviceExt;

use crate::camera::Camera;
use crate::mesh::{create_box, create_circle, create_rect, create_sphere, Vertex};
use crate::models::{fit_matrix, ModelCache};
use crate::sprite::{
    blink_hidden, entity_frame, parallax_offset, sprite_quad_size, sprite_uv_rect, tile_repeats,
};
use crate::textures::TextureCache;

/// How much the selected entity is mixed towards white.
const HIGHLIGHT_AMOUNT: f32 = 0.45;

/// Errors produced by `MotorRenderer`.
#[derive(Debug, Error)]
pub enum RenderError {
    #[error("no suitable GPU or software adapter found")]
    NoAdapter,
    #[error("failed to request wgpu device: {0}")]
    RequestDevice(#[from] wgpu::RequestDeviceError),
    #[error("failed to map staging buffer: {0}")]
    BufferMap(#[from] wgpu::BufferAsyncError),
    #[error("failed to encode PNG image: {0}")]
    ImageEncode(#[from] image::ImageError),
    #[error("invalid render target dimensions: {width}x{height}")]
    InvalidDimensions { width: u32, height: u32 },
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    mode_2d: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
}

#[repr(C)]
#[derive(Debug, Clone, Copy, Pod, Zeroable)]
struct EntityUniform {
    model: [[f32; 4]; 4],
    color: [f32; 4],
    /// Sprite frame `[u0, v0, du, dv]`.
    uv_rect: [f32; 4],
    /// x: textured (0/1), y: highlight amount.
    flags: [f32; 4],
}

pub(crate) struct GpuMesh {
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
    index_format: wgpu::IndexFormat,
}

impl GpuMesh {
    /// A mesh with 32-bit indices (loaded models can exceed 65 535 vertices).
    pub(crate) fn from_u32(
        device: &wgpu::Device,
        label: &str,
        vertices: &[Vertex],
        indices: &[u32],
    ) -> Self {
        let mut mesh = Self::from_bytes(device, label, vertices, bytemuck::cast_slice(indices));
        mesh.index_count = indices.len() as u32;
        mesh.index_format = wgpu::IndexFormat::Uint32;
        mesh
    }

    fn from_bytes(device: &wgpu::Device, label: &str, vertices: &[Vertex], indices: &[u8]) -> Self {
        let vertex_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}_vb")),
            contents: bytemuck::cast_slice(vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some(&format!("{label}_ib")),
            contents: indices,
            usage: wgpu::BufferUsages::INDEX,
        });
        Self {
            vertex_buffer,
            index_buffer,
            index_count: 0,
            index_format: wgpu::IndexFormat::Uint16,
        }
    }

    fn from_data(device: &wgpu::Device, label: &str, vertices: &[Vertex], indices: &[u16]) -> Self {
        let mut mesh = Self::from_bytes(device, label, vertices, bytemuck::cast_slice(indices));
        mesh.index_count = indices.len() as u32;
        mesh
    }
}

struct DepthTarget {
    _texture: wgpu::Texture,
    view: wgpu::TextureView,
    width: u32,
    height: u32,
}

impl DepthTarget {
    fn create(device: &wgpu::Device, width: u32, height: u32) -> Self {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("motor_depth_texture"),
            size: wgpu::Extent3d {
                width: width.max(1),
                height: height.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Depth32Float,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        Self {
            _texture: texture,
            view,
            width,
            height,
        }
    }
}

/// Which mesh a draw uses: a built-in shape, or primitive `p` of entity `i`'s model.
#[derive(Clone, Copy)]
enum MeshKey {
    Box,
    Sphere,
    Rect,
    Circle,
    Model(usize, usize),
}

/// Which texture a draw binds: none (white), entity `i`'s sprite, or a model texture.
#[derive(Clone, Copy)]
enum TexKey {
    White,
    Sprite(usize),
    Model(usize, usize),
}

/// Native 2D/3D wgpu renderer supporting render-to-view and headless offscreen PNG export.
pub struct MotorRenderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    entity_bind_group_layout: wgpu::BindGroupLayout,
    entity_buffer: wgpu::Buffer,
    entity_bind_group: wgpu::BindGroup,
    entity_stride: u64,
    entity_capacity: usize,
    box_mesh: GpuMesh,
    sphere_mesh: GpuMesh,
    rect_mesh: GpuMesh,
    circle_mesh: GpuMesh,
    depth_target: Option<DepthTarget>,
    textures: TextureCache,
    models: ModelCache,
    highlight: Option<String>,
    /// Sprite files that could not be drawn during the last render.
    last_missing: Vec<String>,
}

impl MotorRenderer {
    /// Creates a new `MotorRenderer` from an existing `wgpu::Device`, `wgpu::Queue`, and target `TextureFormat`.
    pub fn new(
        device: wgpu::Device,
        queue: wgpu::Queue,
        target_format: wgpu::TextureFormat,
    ) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("motor_shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("camera_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<CameraUniform>() as u64
                        ),
                    },
                    count: None,
                }],
            });

        let entity_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("entity_bgl"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: NonZeroU64::new(
                            std::mem::size_of::<EntityUniform>() as u64
                        ),
                    },
                    count: None,
                }],
            });

        let textures = TextureCache::new(&device, &queue);

        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("motor_pipeline_layout"),
            bind_group_layouts: &[
                &camera_bind_group_layout,
                &entity_bind_group_layout,
                textures.layout(),
            ],
            push_constant_ranges: &[],
        });

        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("motor_pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[Vertex::desc()],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: target_format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: wgpu::PipelineCompilationOptions::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                polygon_mode: wgpu::PolygonMode::Fill,
                unclipped_depth: false,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: wgpu::TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: wgpu::CompareFunction::Less,
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            multiview: None,
            cache: None,
        });

        let camera_uniform = CameraUniform {
            view_proj: Mat4::IDENTITY.to_cols_array_2d(),
            mode_2d: 0,
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("camera_uniform_buffer"),
            contents: bytemuck::bytes_of(&camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("camera_bg"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let min_align = device.limits().min_uniform_buffer_offset_alignment as u64;
        let entity_size = std::mem::size_of::<EntityUniform>() as u64;
        let entity_stride = entity_size.div_ceil(min_align) * min_align;
        let entity_capacity = 64usize;
        let (entity_buffer, entity_bind_group) = Self::create_entity_buffer(
            &device,
            &entity_bind_group_layout,
            entity_stride,
            entity_capacity,
        );

        let (box_v, box_i) = create_box();
        let (sphere_v, sphere_i) = create_sphere(24, 16);
        let (rect_v, rect_i) = create_rect();
        let (circle_v, circle_i) = create_circle(32);
        let models = ModelCache::new(&device);

        Self {
            box_mesh: GpuMesh::from_data(&device, "box", &box_v, &box_i),
            sphere_mesh: GpuMesh::from_data(&device, "sphere", &sphere_v, &sphere_i),
            rect_mesh: GpuMesh::from_data(&device, "rect", &rect_v, &rect_i),
            circle_mesh: GpuMesh::from_data(&device, "circle", &circle_v, &circle_i),
            device,
            queue,
            pipeline,
            camera_buffer,
            camera_bind_group,
            entity_bind_group_layout,
            entity_buffer,
            entity_bind_group,
            entity_stride,
            entity_capacity,
            depth_target: None,
            models,
            textures,
            highlight: None,
            last_missing: Vec::new(),
        }
    }

    /// Creates a headless `MotorRenderer` targeting `Rgba8UnormSrgb`, trying hardware and software fallback adapters.
    pub fn new_headless() -> Result<Self, RenderError> {
        Self::new_headless_on(&wgpu::Instance::new(&wgpu::InstanceDescriptor::default()))
    }

    /// Like [`Self::new_headless`], on an instance that is already open.
    pub fn new_headless_on(instance: &wgpu::Instance) -> Result<Self, RenderError> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
        }))
        .or_else(|| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
            }))
        })
        .ok_or(RenderError::NoAdapter)?;

        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default(), None))?;

        Ok(Self::new(
            device,
            queue,
            wgpu::TextureFormat::Rgba8UnormSrgb,
        ))
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    /// Folder that `img(...)` paths are relative to (the scene's `assets/`). Changing it
    /// drops textures loaded from the previous folder.
    pub fn set_assets_dir(&mut self, dir: Option<PathBuf>) {
        self.models.set_dir(dir.clone());
        self.textures.set_dir(dir);
    }

    /// Reloads image files that changed, appeared or disappeared since they were loaded.
    pub fn refresh_assets(&mut self) {
        self.textures.refresh();
        self.models.refresh();
    }

    /// Image and model files that could not be drawn in the last render (sorted). Those
    /// entities were drawn as their plain shape and color (or their image) instead.
    pub fn missing_assets(&self) -> Vec<String> {
        self.last_missing.clone()
    }

    /// Entity drawn lightened (the selection in Studio).
    pub fn set_highlight(&mut self, id: Option<&str>) {
        self.highlight = id.map(str::to_string);
    }

    /// Renders `world` from `camera` into `target_view`, automatically managing depth buffer resizing.
    pub fn render_to_view(
        &mut self,
        world: &World,
        camera: &Camera,
        target_view: &wgpu::TextureView,
        width: u32,
        height: u32,
    ) {
        if width == 0 || height == 0 {
            return;
        }

        let needs_depth = match &self.depth_target {
            Some(dt) => dt.width != width || dt.height != height,
            None => true,
        };
        if needs_depth {
            self.depth_target = Some(DepthTarget::create(&self.device, width, height));
        }

        let aspect = width as f32 / height as f32;
        let camera_uniform = CameraUniform {
            view_proj: camera.view_proj(aspect).to_cols_array_2d(),
            mode_2d: u32::from(camera.mode == SceneMode::D2),
            _pad0: 0,
            _pad1: 0,
            _pad2: 0,
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        // Load models and sprite textures first; entities whose files fail fall back to
        // their image or shape.
        let mut modeled = Vec::with_capacity(world.entities.len());
        let mut textured = Vec::with_capacity(world.entities.len());
        let mut missing = Vec::new();
        for entity in &world.entities {
            let has_model = match &entity.model {
                Some(m) => {
                    let ok = self.models.ensure(
                        &self.device,
                        &self.queue,
                        self.textures.layout(),
                        &m.file,
                    );
                    if !ok {
                        missing.push(m.file.clone());
                    }
                    ok
                }
                None => false,
            };
            modeled.push(has_model);
            let has_sprite = match (&entity.sprite, has_model) {
                (Some(sprite), false) => {
                    let ok = self
                        .textures
                        .ensure(&self.device, &self.queue, &sprite.file);
                    if !ok {
                        missing.push(sprite.file.clone());
                    }
                    ok
                }
                _ => false,
            };
            textured.push(has_sprite);
        }
        missing.sort();
        missing.dedup();
        self.last_missing = missing;

        // One draw per shape, sprite, or model primitive.
        let mut draws: Vec<(MeshKey, TexKey, EntityUniform)> = Vec::new();
        for (i, entity) in world.entities.iter().enumerate() {
            let t = &entity.transform;
            // DSL rotations are in degrees.
            let rot = Quat::from_euler(
                EulerRot::XYZ,
                t.rot.x.to_radians(),
                t.rot.y.to_radians(),
                t.rot.z.to_radians(),
            );
            let highlight = if self.highlight.as_deref() == Some(entity.id.as_str()) {
                HIGHLIGHT_AMOUNT
            } else {
                0.0
            };
            if entity.hp.is_some_and(|h| blink_hidden(h.invuln)) {
                continue;
            }
            if modeled[i] {
                let file = &entity.model.as_ref().expect("modeled").file;
                let model = self.models.get(file).expect("model loaded");
                let fit = entity.model.as_ref().expect("modeled").fit;
                let local = fit_matrix(fit, &entity.shape, model.min, model.max);
                let world_m = Mat4::from_scale_rotation_translation(t.scale, rot, t.pos) * local;
                for (p, prim) in model.primitives.iter().enumerate() {
                    let tex = if prim.texture.is_some() {
                        TexKey::Model(i, p)
                    } else {
                        TexKey::White
                    };
                    draws.push((
                        MeshKey::Model(i, p),
                        tex,
                        EntityUniform {
                            model: world_m.to_cols_array_2d(),
                            color: prim.color,
                            uv_rect: [0.0, 0.0, 1.0, 1.0],
                            flags: [0.0, highlight, 0.0, 0.0],
                        },
                    ));
                }
                continue;
            }
            let sprite = entity.sprite.as_ref().filter(|_| textured[i]);
            let shape_scale = match (sprite, entity.shape) {
                (Some(_), shape) => sprite_quad_size(&shape).extend(1.0),
                (None, Shape::Box { size }) => size,
                (None, Shape::Sphere { radius }) => Vec3::splat(radius),
                (None, Shape::Rect { size }) => Vec3::new(size.x, size.y, 1.0),
                (None, Shape::Circle { radius }) => Vec3::new(radius, radius, 1.0),
            };
            let mut pos = t.pos;
            if let (Some(s), SceneMode::D2) = (sprite, world.config.mode) {
                pos += parallax_offset(camera.pan, s.parallax).extend(0.0);
            }
            let model = Mat4::from_scale_rotation_translation(t.scale * shape_scale, rot, pos);
            let uv_rect = match sprite {
                Some(s) => sprite_uv_rect(
                    entity_frame(entity, world.tick, s.fps, s.frames),
                    s.frames,
                    entity.facing_left,
                ),
                None => [0.0, 0.0, 1.0, 1.0],
            };
            let repeats = match sprite {
                Some(s) => {
                    let [w, h] = self.textures.size(&s.file).unwrap_or([1, 1]);
                    let frame_px = [w / s.frames.max(1), h];
                    tile_repeats(s.tile, frame_px, (t.scale * shape_scale).truncate())
                }
                None => [0.0, 0.0],
            };
            let mesh = match (sprite, entity.shape) {
                (Some(_), _) => MeshKey::Rect,
                (None, Shape::Box { .. }) => MeshKey::Box,
                (None, Shape::Sphere { .. }) => MeshKey::Sphere,
                (None, Shape::Rect { .. }) => MeshKey::Rect,
                (None, Shape::Circle { .. }) => MeshKey::Circle,
            };
            draws.push((
                mesh,
                if sprite.is_some() {
                    TexKey::Sprite(i)
                } else {
                    TexKey::White
                },
                EntityUniform {
                    model: model.to_cols_array_2d(),
                    color: entity.color,
                    uv_rect,
                    flags: [
                        f32::from(u8::from(sprite.is_some())),
                        highlight,
                        repeats[0],
                        repeats[1],
                    ],
                },
            ));
        }

        if draws.len() > self.entity_capacity {
            let new_cap = draws.len().next_power_of_two();
            let (buf, bg) = Self::create_entity_buffer(
                &self.device,
                &self.entity_bind_group_layout,
                self.entity_stride,
                new_cap,
            );
            self.entity_buffer = buf;
            self.entity_bind_group = bg;
            self.entity_capacity = new_cap;
        }
        if !draws.is_empty() {
            let stride = self.entity_stride as usize;
            let mut staging = vec![0u8; draws.len() * stride];
            for (i, (_, _, uniform)) in draws.iter().enumerate() {
                let bytes = bytemuck::bytes_of(uniform);
                staging[i * stride..i * stride + bytes.len()].copy_from_slice(bytes);
            }
            self.queue.write_buffer(&self.entity_buffer, 0, &staging);
        }

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("motor_render_encoder"),
            });

        let bg = world.config.bg;
        let depth_view = &self
            .depth_target
            .as_ref()
            .expect("depth target created")
            .view;

        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("motor_render_pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target_view,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: bg[0] as f64,
                            g: bg[1] as f64,
                            b: bg[2] as f64,
                            a: bg[3] as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                }),
                occlusion_query_set: None,
                timestamp_writes: None,
            });

            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);

            let model_of = |i: usize| {
                world.entities[i]
                    .model
                    .as_ref()
                    .and_then(|m| self.models.get(&m.file))
            };
            for (d, (mesh_key, tex_key, _)) in draws.iter().enumerate() {
                let mesh = match *mesh_key {
                    MeshKey::Box => &self.box_mesh,
                    MeshKey::Sphere => &self.sphere_mesh,
                    MeshKey::Rect => &self.rect_mesh,
                    MeshKey::Circle => &self.circle_mesh,
                    MeshKey::Model(i, p) => &model_of(i).expect("model loaded").primitives[p].mesh,
                };
                let texture = match *tex_key {
                    TexKey::White => self.textures.white(),
                    TexKey::Sprite(i) => world.entities[i]
                        .sprite
                        .as_ref()
                        .and_then(|s| self.textures.bind_group(&s.file))
                        .unwrap_or(self.textures.white()),
                    TexKey::Model(i, p) => model_of(i)
                        .and_then(|m| m.primitives[p].texture.as_ref())
                        .unwrap_or(self.textures.white()),
                };
                let dynamic_offset = (d as u64 * self.entity_stride) as u32;
                pass.set_bind_group(1, &self.entity_bind_group, &[dynamic_offset]);
                pass.set_bind_group(2, texture, &[]);
                pass.set_vertex_buffer(0, mesh.vertex_buffer.slice(..));
                pass.set_index_buffer(mesh.index_buffer.slice(..), mesh.index_format);
                pass.draw_indexed(0..mesh.index_count, 0, 0..1);
            }
        }

        self.queue.submit(Some(encoder.finish()));
    }

    /// Renders `world` offscreen and returns PNG-encoded RGBA8 bytes.
    pub fn render_offscreen_png(
        &mut self,
        world: &World,
        camera: &Camera,
        width: u32,
        height: u32,
    ) -> Result<Vec<u8>, RenderError> {
        if width == 0 || height == 0 {
            return Err(RenderError::InvalidDimensions { width, height });
        }

        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("motor_offscreen_texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());

        self.render_to_view(world, camera, &view, width, height);

        let unpadded_bytes_per_row = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let buffer_size = (padded_bytes_per_row * height) as u64;

        let staging_buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("motor_offscreen_staging"),
            size: buffer_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("motor_copy_encoder"),
            });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_buffer,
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
        self.queue.submit(Some(encoder.finish()));

        let slice = staging_buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        self.device.poll(wgpu::Maintain::Wait);
        rx.recv().expect("map_async callback dropped")?;

        let mapped = slice.get_mapped_range();
        let mut pixels = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
        for row in 0..height as usize {
            let start = row * padded_bytes_per_row as usize;
            let end = start + unpadded_bytes_per_row as usize;
            pixels.extend_from_slice(&mapped[start..end]);
        }
        drop(mapped);
        staging_buffer.unmap();

        let mut png_bytes = Vec::new();
        let encoder = image::codecs::png::PngEncoder::new(&mut png_bytes);
        encoder.write_image(&pixels, width, height, image::ExtendedColorType::Rgba8)?;

        Ok(png_bytes)
    }

    fn create_entity_buffer(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        stride: u64,
        capacity: usize,
    ) -> (wgpu::Buffer, wgpu::BindGroup) {
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("entity_uniform_buffer"),
            size: stride * capacity.max(1) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("entity_bg"),
            layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &buffer,
                    offset: 0,
                    size: NonZeroU64::new(std::mem::size_of::<EntityUniform>() as u64),
                }),
            }],
        });
        (buffer, bind_group)
    }
}
