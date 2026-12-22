//! GPU texture cache for sprite PNGs in the scene's `assets/` folder.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use wgpu::util::DeviceExt;

enum Entry {
    Loaded {
        bind_group: wgpu::BindGroup,
        size: [u32; 2],
        mtime: Option<SystemTime>,
    },
    /// Missing, unreadable, not a PNG, or too large. Retried when the file changes.
    Failed { mtime: Option<SystemTime> },
}

impl Entry {
    fn mtime(&self) -> Option<SystemTime> {
        match self {
            Entry::Loaded { mtime, .. } | Entry::Failed { mtime } => *mtime,
        }
    }
}

/// One texture per image file, keyed by its path relative to `assets/`.
pub(crate) struct TextureCache {
    dir: Option<PathBuf>,
    entries: HashMap<String, Entry>,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    white: wgpu::BindGroup,
}

impl TextureCache {
    pub(crate) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Self {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite_bgl"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        // Nearest filtering keeps pixel art crisp.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprite_sampler"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            ..Default::default()
        });
        let white = create_bind_group(device, queue, &layout, &sampler, 1, 1, &[255; 4]);
        Self {
            dir: None,
            entries: HashMap::new(),
            layout,
            sampler,
            white,
        }
    }

    pub(crate) fn layout(&self) -> &wgpu::BindGroupLayout {
        &self.layout
    }

    /// Bound for entities drawn without a sprite.
    pub(crate) fn white(&self) -> &wgpu::BindGroup {
        &self.white
    }

    /// Switches the `assets/` folder; textures from another folder are dropped.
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

    /// Loads `file` if it is not cached yet. Returns whether a texture is available.
    pub(crate) fn ensure(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        file: &str,
    ) -> bool {
        if !self.entries.contains_key(file) {
            let entry = self.load(device, queue, file);
            self.entries.insert(file.to_string(), entry);
        }
        matches!(self.entries.get(file), Some(Entry::Loaded { .. }))
    }

    /// Width and height in pixels of a loaded image.
    pub(crate) fn size(&self, file: &str) -> Option<[u32; 2]> {
        match self.entries.get(file) {
            Some(Entry::Loaded { size, .. }) => Some(*size),
            _ => None,
        }
    }

    pub(crate) fn bind_group(&self, file: &str) -> Option<&wgpu::BindGroup> {
        match self.entries.get(file) {
            Some(Entry::Loaded { bind_group, .. }) => Some(bind_group),
            _ => None,
        }
    }

    fn load(&self, device: &wgpu::Device, queue: &wgpu::Queue, file: &str) -> Entry {
        let Some(dir) = &self.dir else {
            return Entry::Failed { mtime: None };
        };
        let path = dir.join(file);
        let mtime = file_mtime(&path);
        let decoded = std::fs::read(&path)
            .ok()
            .and_then(|bytes| {
                image::load_from_memory_with_format(&bytes, image::ImageFormat::Png).ok()
            })
            .map(|img| img.to_rgba8());
        let max = device.limits().max_texture_dimension_2d;
        match decoded {
            Some(img)
                if img.width() > 0
                    && img.height() > 0
                    && img.width() <= max
                    && img.height() <= max =>
            {
                Entry::Loaded {
                    bind_group: create_bind_group(
                        device,
                        queue,
                        &self.layout,
                        &self.sampler,
                        img.width(),
                        img.height(),
                        img.as_raw(),
                    ),
                    size: [img.width(), img.height()],
                    mtime,
                }
            }
            _ => Entry::Failed { mtime },
        }
    }
}

fn file_mtime(path: &Path) -> Option<SystemTime> {
    std::fs::metadata(path).ok()?.modified().ok()
}

pub(crate) fn create_bind_group(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    layout: &wgpu::BindGroupLayout,
    sampler: &wgpu::Sampler,
    width: u32,
    height: u32,
    rgba: &[u8],
) -> wgpu::BindGroup {
    let texture = device.create_texture_with_data(
        queue,
        &wgpu::TextureDescriptor {
            label: Some("sprite_texture"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        wgpu::util::TextureDataOrder::LayerMajor,
        rgba,
    );
    let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("sprite_bg"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
