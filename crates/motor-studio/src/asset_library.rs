//! The scene's `assets/` folder in Studio: listing, thumbnails, PNG import, and helpers to
//! turn an image into a new element.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

pub use motor_core::assets::AssetInfo;
use motor_core::assets::{list_png_assets, png_dimensions};
use motor_core::{ElementDef, SceneMode, Shape, Sprite, World};

const RESCAN_INTERVAL: Duration = Duration::from_secs(1);

/// Makes a file name usable inside `img(...)`: whitespace, parentheses, `\`, `/` and `:`
/// become `_`, and a `.png` extension in any case becomes lowercase `.png`.
pub fn sanitize_file_name(name: &str) -> String {
    let mut clean: String = name
        .chars()
        .map(|c| {
            if c.is_whitespace() || matches!(c, '(' | ')' | '\\' | '/' | ':') {
                '_'
            } else {
                c
            }
        })
        .collect();
    if clean.to_ascii_lowercase().ends_with(".png") {
        clean.truncate(clean.len() - 4);
        clean.push_str(".png");
    }
    clean
}

/// Copies the PNG at `src` into `assets_dir` (created if needed) and returns the stored file
/// name. Identical content under the same name is reused; different content gets `-2`, `-3`…
pub fn import_png(src: &Path, assets_dir: &Path) -> Result<String, String> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    if !name.to_ascii_lowercase().ends_with(".png") {
        return Err(format!("Solo se pueden importar imágenes PNG ({name})"));
    }
    let bytes = std::fs::read(src).map_err(|e| format!("No se pudo leer {name}: {e}"))?;
    if png_dimensions(&bytes).is_none() {
        return Err(format!("{name} no es un PNG válido"));
    }
    std::fs::create_dir_all(assets_dir)
        .map_err(|e| format!("No se pudo crear {}: {e}", assets_dir.display()))?;

    let clean = sanitize_file_name(&name);
    let stem = match clean.strip_suffix(".png") {
        Some("") | None => "imagen",
        Some(stem) => stem,
    };
    for n in 1.. {
        let candidate = if n == 1 {
            format!("{stem}.png")
        } else {
            format!("{stem}-{n}.png")
        };
        let target = assets_dir.join(&candidate);
        match std::fs::read(&target) {
            Ok(existing) if existing == bytes => return Ok(candidate),
            Ok(_) => continue,
            Err(_) => {
                std::fs::write(&target, &bytes)
                    .map_err(|e| format!("No se pudo copiar {name}: {e}"))?;
                return Ok(candidate);
            }
        }
    }
    unreachable!("the candidate loop only ends by returning")
}

/// Sprite-sheet guess: a strip of square frames (`64×16` → 4); otherwise a single frame.
pub fn guess_frames(width: u32, height: u32) -> u32 {
    if height > 0 && width > height && width.is_multiple_of(height) {
        width / height
    } else {
        1
    }
}

/// An unused, valid element name taken from an image file name (`sub/Bat Grande.png` →
/// `Bat_Grande`, `heroe.png` → `heroe2` when `heroe` exists).
pub fn element_name_for_file(file: &str, world: &World) -> String {
    let last = file.rsplit('/').next().unwrap_or(file);
    let stem = if last.to_ascii_lowercase().ends_with(".png") {
        &last[..last.len() - 4]
    } else {
        last
    };
    let cleaned: String = stem
        .chars()
        .map(|c| {
            if c.is_whitespace() || c == '(' || c == ')' {
                '_'
            } else {
                c
            }
        })
        .collect();
    let base = cleaned.trim_start_matches(['+', '-', '@', '#', ':']);
    let base = if base.is_empty() { "elemento" } else { base };
    if world.element(base).is_none() {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}{n}"))
        .find(|name| world.element(name).is_none())
        .expect("unbounded range always yields a free name")
}

/// A new element showing `info`: one frame is 1 unit tall and keeps its aspect ratio.
pub fn element_for_asset(info: &AssetInfo, name: String, mode: SceneMode) -> ElementDef {
    let frames = guess_frames(info.width, info.height);
    let width = if info.height == 0 {
        1.0
    } else {
        (info.width / frames) as f32 / info.height as f32
    };
    let shape = match mode {
        SceneMode::D2 => Shape::Rect {
            size: glam::Vec2::new(width, 1.0),
        },
        SceneMode::D3 => Shape::Box {
            size: glam::Vec3::new(width, 1.0, 1.0),
        },
    };
    let mut def = ElementDef::new(name, shape);
    def.sprite = Some(Sprite {
        frames,
        ..Sprite::still(info.file.clone())
    });
    def.has_collider = true;
    def
}

/// Opens `dir` (created if missing) in the system file manager.
pub fn open_in_file_manager(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    let opener = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(opener)
        .arg(dir)
        .spawn()
        .map(|_| ())
}

/// The PNG files of the scene's `assets/` folder, re-scanned at most once per second, with
/// lazily loaded egui thumbnails.
#[derive(Default)]
pub struct AssetLibrary {
    dir: Option<PathBuf>,
    files: Vec<AssetInfo>,
    last_scan: Option<Instant>,
    thumbs: HashMap<String, (Option<SystemTime>, Option<egui::TextureHandle>)>,
}

impl AssetLibrary {
    pub fn set_dir(&mut self, dir: Option<PathBuf>) {
        if dir != self.dir {
            *self = Self {
                dir,
                ..Self::default()
            };
        }
    }

    pub fn dir(&self) -> Option<&Path> {
        self.dir.as_deref()
    }

    /// Re-scans the folder if the last scan is older than a second.
    pub fn poll(&mut self) {
        let due = self
            .last_scan
            .is_none_or(|t| t.elapsed() >= RESCAN_INTERVAL);
        if due {
            self.rescan();
        }
    }

    pub fn rescan(&mut self) {
        self.files = self.dir.as_deref().map(list_png_assets).unwrap_or_default();
        self.last_scan = Some(Instant::now());
    }

    pub fn files(&self) -> &[AssetInfo] {
        &self.files
    }

    /// Thumbnail of `file`, reloaded when the file changes. `None` if it can't be decoded.
    pub fn thumbnail(&mut self, ctx: &egui::Context, file: &str) -> Option<egui::TextureHandle> {
        let path = self.dir.as_ref()?.join(file);
        let mtime = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
        if let Some((cached_mtime, handle)) = self.thumbs.get(file) {
            if *cached_mtime == mtime {
                return handle.clone();
            }
        }
        let handle = image::open(&path).ok().map(|img| {
            let rgba = img.to_rgba8();
            let size = [rgba.width() as usize, rgba.height() as usize];
            let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
            ctx.load_texture(
                format!("asset:{file}"),
                color,
                egui::TextureOptions::NEAREST,
            )
        });
        self.thumbs
            .insert(file.to_string(), (mtime, handle.clone()));
        handle
    }
}

/// Native file dialogs (PNG import, scene open). Runs off the UI thread (except on macOS, which
/// requires the main thread) so the window keeps responding while it is open.
#[derive(Default)]
pub struct FilePicker {
    rx: Option<Receiver<Vec<PathBuf>>>,
}

impl FilePicker {
    pub fn is_open(&self) -> bool {
        self.rx.is_some()
    }

    pub fn open(&mut self) {
        self.spawn(|| {
            rfd::FileDialog::new()
                .set_title("Importar imágenes PNG")
                .add_filter("Imágenes PNG", &["png", "PNG"])
                .pick_files()
                .unwrap_or_default()
        });
    }

    /// Native "open file" dialog for one scene file, starting in `start_dir` when given.
    pub fn open_scene_file(&mut self, start_dir: Option<PathBuf>) {
        self.spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .set_title("Abrir escena")
                .add_filter("Escenas de Orbit Engine", &["dsl", "DSL"]);
            if let Some(dir) = start_dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.pick_file().into_iter().collect()
        });
    }

    fn spawn(&mut self, choose: impl FnOnce() -> Vec<PathBuf> + Send + 'static) {
        if self.rx.is_some() {
            return;
        }
        let (tx, rx) = mpsc::channel();
        let pick = move || {
            let _ = tx.send(choose());
        };
        if cfg!(target_os = "macos") {
            pick();
        } else {
            std::thread::spawn(pick);
        }
        self.rx = Some(rx);
    }

    /// The chosen files once the dialog closes (empty if cancelled).
    pub fn poll(&mut self) -> Option<Vec<PathBuf>> {
        let result = match self.rx.as_ref()?.try_recv() {
            Ok(files) => Some(files),
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Some(Vec::new()),
        };
        self.rx = None;
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::{apply_patch, parse_dsl, serialize_dsl, SceneMode, Shape, World};
    use std::path::{Path, PathBuf};

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("aif-studio-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_png(path: &Path, w: u32, h: u32, rgba: [u8; 4]) {
        image::RgbaImage::from_pixel(w, h, image::Rgba(rgba))
            .save_with_format(path, image::ImageFormat::Png)
            .unwrap();
    }

    #[test]
    fn sanitize_cases() {
        assert_eq!(
            sanitize_file_name("Héroe Final (1).PNG"),
            "Héroe_Final__1_.png"
        );
        assert_eq!(sanitize_file_name("a:b.png"), "a_b.png");
    }

    #[test]
    fn imported_name_is_valid_in_img() {
        let src = temp_dir("valid-src");
        let dst = temp_dir("valid-dst");
        let file = src.join("Héroe Final (1).PNG");
        write_png(&file, 4, 4, [1, 2, 3, 255]);
        let name = import_png(&file, &dst).unwrap();
        assert!(
            motor_core::assets::validate_asset_path(&name).is_ok(),
            "{name}"
        );
        let mut w = parse_dsl("scene t\ne a @rect(1,1) at(0,0)").unwrap();
        apply_patch(&mut w, &format!("p a img({name})")).unwrap();
        assert!(serialize_dsl(&w).contains(&format!("img({name})")));
        assert!(dst.join(&name).exists());
    }

    #[test]
    fn import_reuses_identical_and_numbers_different() {
        let src = temp_dir("reuse-src");
        let dst = temp_dir("reuse-dst");
        let a = src.join("a.png");
        write_png(&a, 4, 4, [255, 0, 0, 255]);
        assert_eq!(import_png(&a, &dst).unwrap(), "a.png");
        assert_eq!(import_png(&a, &dst).unwrap(), "a.png");
        write_png(&a, 4, 4, [0, 255, 0, 255]);
        assert_eq!(import_png(&a, &dst).unwrap(), "a-2.png");
        write_png(&a, 4, 4, [0, 0, 255, 255]);
        assert_eq!(import_png(&a, &dst).unwrap(), "a-3.png");
    }

    #[test]
    fn import_rejects_non_png() {
        let src = temp_dir("reject-src");
        let dst = temp_dir("reject-dst");
        std::fs::write(src.join("x.jpg"), "jpeg?").unwrap();
        std::fs::write(src.join("fake.png"), "not an image").unwrap();
        let err = import_png(&src.join("x.jpg"), &dst).unwrap_err();
        assert!(err.contains("PNG"), "{err}");
        let err = import_png(&src.join("fake.png"), &dst).unwrap_err();
        assert!(err.contains("no es un PNG válido"), "{err}");
    }

    #[test]
    fn guess_frames_cases() {
        assert_eq!(guess_frames(64, 16), 4);
        assert_eq!(guess_frames(16, 16), 1);
        assert_eq!(guess_frames(10, 3), 1);
        assert_eq!(guess_frames(0, 0), 1);
        assert_eq!(guess_frames(16, 64), 1);
    }

    #[test]
    fn element_names_from_files() {
        let empty = World::new();
        assert_eq!(
            element_name_for_file("sub/Bat Grande.png", &empty),
            "Bat_Grande"
        );
        assert_eq!(element_name_for_file("+.png", &empty), "elemento");
        let w = parse_dsl("scene t\ndef heroe @rect(1,1)").unwrap();
        assert_eq!(element_name_for_file("heroe.png", &w), "heroe2");
    }

    #[test]
    fn element_for_strip() {
        let strip = AssetInfo {
            file: "heroe.png".into(),
            width: 64,
            height: 16,
            ..AssetInfo::default()
        };
        let d = element_for_asset(&strip, "heroe".into(), SceneMode::D2);
        assert_eq!(
            motor_core::format_def(&d),
            "def heroe @rect(1,1) img(heroe.png frames=4) +col"
        );
        let wide = AssetInfo {
            file: "wide.png".into(),
            width: 48,
            height: 32,
            ..AssetInfo::default()
        };
        let d = element_for_asset(&wide, "wide".into(), SceneMode::D2);
        assert_eq!(
            motor_core::format_def(&d),
            "def wide @rect(1.5,1) img(wide.png) +col"
        );
        let d = element_for_asset(&wide, "wide".into(), SceneMode::D3);
        assert!(matches!(d.shape, Shape::Box { .. }));
    }
}
