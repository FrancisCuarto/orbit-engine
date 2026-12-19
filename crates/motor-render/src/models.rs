//! GPU cache for `.glb` models in the scene's `assets/` folder (`mdl(...)`), and how a
//! model is fitted to its entity's shape.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use glam::{Mat3, Mat4, Vec3};
use motor_core::{ModelFit, Shape};

use crate::mesh::Vertex;
use crate::renderer::GpuMesh;
use crate::textures::create_bind_group;

/// Size of the box a model is fitted into: the shape's full extent. Flat shapes get a depth
/// equal to their smaller side so 3D models keep their proportions.
fn shape_extent(shape: &Shape) -> Vec3 {
    match *shape {
        Shape::Box { size } => size,
        Shape::Sphere { radius } | Shape::Circle { radius } => Vec3::splat(2.0 * radius),
        Shape::Rect { size } => Vec3::new(size.x, size.y, size.x.min(size.y)),
    }
}

/// Local transform that places a model with bounds `min..max` over `shape` (before the
/// entity's own position, rotation and scale).
///
/// - `Contain`: uniform scale so the model fits inside the shape, centered on it.
/// - `Stretch`: per-axis scale so it fills the shape, centered on it.
/// - `None`: the model as authored, its origin at the entity position.
pub fn fit_matrix(fit: ModelFit, shape: &Shape, min: Vec3, max: Vec3) -> Mat4 {
    const EPS: f32 = 1e-6;
    let size = max - min;
    let center = (min + max) * 0.5;
    let extent = shape_extent(shape);
    let ratio = |i: usize| (size[i] > EPS).then(|| extent[i] / size[i]);
    let scale = match fit {
        ModelFit::None => return Mat4::IDENTITY,
        ModelFit::Contain => {
            let s = (0..3).filter_map(ratio).fold(f32::INFINITY, f32::min);
            Vec3::splat(if s.is_finite() { s } else { 1.0 })
        }
        ModelFit::Stretch => Vec3::new(
            ratio(0).unwrap_or(1.0),
            ratio(1).unwrap_or(1.0),
            ratio(2).unwrap_or(1.0),
        ),
    };
    Mat4::from_scale(scale) * Mat4::from_translation(-center)
}

/// One drawable piece of a model: a mesh with node transforms baked in, its base color and
/// optional base color texture.
pub(crate) struct GpuPrimitive {
    pub(crate) mesh: GpuMesh,
    pub(crate) color: [f32; 4],
    pub(crate) texture: Option<wgpu::BindGroup>,
}

pub(crate) struct LoadedModel {
    pub(crate) primitives: Vec<GpuPrimitive>,
    pub(crate) min: Vec3,
    pub(crate) max: Vec3,
}

enum Entry {
    Loaded {
        model: LoadedModel,
        mtime: Option<SystemTime>,
    },
    /// Missing, unreadable or not a usable GLB. Retried when the file changes.
    Failed { mtime: Option<SystemTime> },
}

impl Entry {
    fn mtime(&self) -> Option<SystemTime> {
        match self {
            Entry::Loaded { mtime, .. } | Entry::Failed { mtime } => *mtime,
        }
    }
}

/// One loaded model per `.glb` file, keyed by its path relative to `assets/`.
pub(crate) struct ModelCache {
    dir: Option<PathBuf>,
    entries: HashMap<String, Entry>,
    sampler: wgpu::Sampler,
}

impl ModelCache {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        // Model textures are usually painted, tiled art: smooth and repeating.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("model_sampler"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Self {
            dir: None,
            entries: HashMap::new(),
            sampler,
        }
    }

    pub(crate) fn set_dir(&mut self, dir: Option<PathBuf>) {
        if dir != self.dir {
            self.dir = dir;
            self.entries.clear();
        }
    }

    /// Forgets every file whose modification time changed (edited, deleted or created).
    pub(crate) fn refresh(&mut self) {
        let Some(dir) = self.dir.clone() else {
            return;
        };
        self.entries
            .retain(|file, entry| file_mtime(&dir.join(file)) == entry.mtime());
    }

    /// Loads `file` if it is not cached yet. Returns whether the model can be drawn.
    pub(crate) fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        file: &str,
    ) -> bool {
        if !self.entries.contains_key(file) {
            let entry = self.load(device, queue, layout, file);
            self.entries.insert(file.to_string(), entry);
        }
        matches!(self.entries.get(file), Some(Entry::Loaded { .. }))
    }

    pub(crate) fn get(&self, file: &str) -> Option<&LoadedModel> {
        match self.entries.get(file) {
            Some(Entry::Loaded { model, .. }) => Some(model),
            _ => None,
        }
    }

    fn load(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        file: &str,
    ) -> Entry {
        let Some(dir) = &self.dir else {
            return Entry::Failed { mtime: None };
        };
        let path = dir.join(file);
        let mtime = file_mtime(&path);
        let model = std::fs::read(&path)
            .ok()
            .and_then(|bytes| self.build(device, queue, layout, &bytes));
        match model {
            Some(model) => Entry::Loaded { model, mtime },
            None => Entry::Failed { mtime },
        }
    }

    fn build(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        layout: &wgpu::BindGroupLayout,
        bytes: &[u8],
    ) -> Option<LoadedModel> {
        let (doc, buffers, images) = gltf::import_slice(bytes).ok()?;
        let max_dim = device.limits().max_texture_dimension_2d;
        let mut textures: HashMap<usize, Option<wgpu::BindGroup>> = HashMap::new();
        let mut primitives = Vec::new();
        let mut bounds: Option<(Vec3, Vec3)> = None;

        let scene = doc.default_scene().or_else(|| doc.scenes().next())?;
        let mut stack: Vec<(gltf::Node, Mat4)> =
            scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = stack.pop() {
            let world = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            if let Some(mesh) = node.mesh() {
                let normal_m = Mat3::from_mat4(world).inverse().transpose();
                for prim in mesh.primitives() {
                    if prim.mode() != gltf::mesh::Mode::Triangles {
                        continue;
                    }
                    let reader = prim.reader(|b| buffers.get(b.index()).map(|d| &d.0[..]));
                    let Some(positions) = reader.read_positions() else {
                        continue;
                    };
                    let positions: Vec<Vec3> = positions
                        .map(|p| world.transform_point3(Vec3::from(p)))
                        .collect();
                    if positions.is_empty() {
                        continue;
                    }
                    let indices: Vec<u32> = match reader.read_indices() {
                        Some(i) => i.into_u32().collect(),
                        None => (0..positions.len() as u32).collect(),
                    };
                    if indices.iter().any(|&i| i as usize >= positions.len()) {
                        return None;
                    }
                    let normals: Vec<Vec3> = match reader.read_normals() {
                        Some(n) => n
                            .map(|n| (normal_m * Vec3::from(n)).normalize_or_zero())
                            .collect(),
                        None => smooth_normals(&positions, &indices),
                    };
                    let uvs: Vec<[f32; 2]> = reader
                        .read_tex_coords(0)
                        .map(|t| t.into_f32().collect())
                        .unwrap_or_default();
                    let vertices: Vec<Vertex> = positions
                        .iter()
                        .enumerate()
                        .map(|(i, p)| Vertex {
                            pos: p.to_array(),
                            normal: normals.get(i).copied().unwrap_or(Vec3::Y).to_array(),
                            uv: uvs.get(i).copied().unwrap_or([0.0, 0.0]),
                        })
                        .collect();
                    for p in &positions {
                        bounds = Some(match bounds {
                            Some((a, b)) => (a.min(*p), b.max(*p)),
                            None => (*p, *p),
                        });
                    }

                    let pbr = prim.material().pbr_metallic_roughness();
                    let texture = pbr.base_color_texture().and_then(|info| {
                        let source = info.texture().source().index();
                        textures
                            .entry(source)
                            .or_insert_with(|| {
                                let img = images.get(source)?;
                                let rgba = to_rgba8(img)?;
                                (img.width > 0
                                    && img.height > 0
                                    && img.width <= max_dim
                                    && img.height <= max_dim)
                                    .then(|| {
                                        create_bind_group(
                                            device,
                                            queue,
                                            layout,
                                            &self.sampler,
                                            img.width,
                                            img.height,
                                            &rgba,
                                        )
                                    })
                            })
                            .clone()
                    });
                    primitives.push(GpuPrimitive {
                        mesh: GpuMesh::from_u32(device, "model", &vertices, &indices),
                        color: pbr.base_color_factor(),
                        texture,
                    });
                }
            }
            stack.extend(node.children().map(|c| (c, world)));
        }
        let (min, max) = bounds?;
        Some(LoadedModel {
            primitives,
            min,
            max,
        })
    }
}

/// Per-vertex normals from the triangles around each vertex (for models without normals).
fn smooth_normals(positions: &[Vec3], indices: &[u32]) -> Vec<Vec3> {
    let mut normals = vec![Vec3::ZERO; positions.len()];
    for tri in indices.as_chunks::<3>().0 {
        let [a, b, c] = tri.map(|i| i as usize);
        let n = (positions[b] - positions[a]).cross(positions[c] - positions[a]);
        for i in [a, b, c] {
            normals[i] += n;
        }
    }
    normals.into_iter().map(Vec3::normalize_or_zero).collect()
}

fn to_rgba8(img: &gltf::image::Data) -> Option<Vec<u8>> {
    use gltf::image::Format;
    let px = &img.pixels;
    Some(match img.format {
        Format::R8G8B8A8 => px.clone(),
        Format::R8G8B8 => px
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[r, g, b]| [r, g, b, 255])
            .collect(),
        Format::R8G8 => px
            .as_chunks::<2>()
            .0
            .iter()
            .flat_map(|&[l, a]| [l, l, l, a])
            .collect(),
        Format::R8 => px.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        _ => return None,
    })
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}
