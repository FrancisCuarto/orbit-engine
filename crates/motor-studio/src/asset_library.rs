//! The scene's `assets/` folder in Studio: listing, thumbnails, import, and
//! helpers to turn an image or a 3D model into a new element.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::{Duration, Instant, SystemTime};

pub use motor_core::assets::AssetInfo;
use motor_core::assets::{glb_info, list_assets, png_dimensions, sound_seconds};
use motor_core::{ElementDef, ModelRef, SceneMode, Shape, Sprite, World};

use crate::i18n::{t, tf};

const RESCAN_INTERVAL: Duration = Duration::from_secs(1);

/// Makes a file name usable inside `img(...)`, `mdl(...)` and the sounds: whitespace, parentheses,
/// `\`, `/` and `:` become `_`, and the extension becomes lowercase.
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
    for ext in [".png", ".glb", ".ogg", ".wav"] {
        if clean.to_ascii_lowercase().ends_with(ext) {
            clean.truncate(clean.len() - 4);
            clean.push_str(ext);
        }
    }
    clean
}

/// Copies the PNG image, `.glb` model or sound at `src` into `assets_dir` (created if needed) and
/// returns the stored file name. Identical content under the same name is reused; different
/// content gets `-2`, `-3`…
pub fn import_asset(src: &Path, assets_dir: &Path) -> Result<String, String> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let lower = name.to_ascii_lowercase();
    let (ext, fallback) = if lower.ends_with(".png") {
        (".png", t("image", "imagen"))
    } else if lower.ends_with(".glb") {
        (".glb", t("model", "modelo"))
    } else if lower.ends_with(".ogg") {
        (".ogg", t("sound", "sonido"))
    } else if lower.ends_with(".wav") {
        (".wav", t("sound", "sonido"))
    } else {
        return Err(tf!(
            "Only PNG images, .glb 3D models or .ogg and .wav sounds can be imported ({name})",
            "Solo se pueden importar imágenes PNG, modelos 3D .glb o sonidos .ogg y .wav ({name})"
        ));
    };
    let bytes = std::fs::read(src)
        .map_err(|e| tf!("Could not read {name}: {e}", "No se pudo leer {name}: {e}"))?;
    if ext == ".png" && png_dimensions(&bytes).is_none() {
        return Err(tf!(
            "{name} is not a valid PNG",
            "{name} no es un PNG válido"
        ));
    }
    if ext == ".glb" && glb_info(&bytes).is_none() {
        return Err(tf!(
            "{name} is not a valid 3D model (.glb)",
            "{name} no es un modelo 3D válido (.glb)"
        ));
    }
    let sound = ext == ".ogg" || ext == ".wav";
    if sound && sound_seconds(std::io::Cursor::new(&bytes)).is_none() {
        return Err(tf!(
            "{name} cannot be used: save it as .wav or as .ogg (Vorbis)",
            "{name} no se puede usar: guárdalo como .wav o como .ogg (Vorbis)"
        ));
    }
    std::fs::create_dir_all(assets_dir).map_err(|e| {
        tf!(
            "Could not create {}: {e}",
            "No se pudo crear {}: {e}",
            assets_dir.display()
        )
    })?;

    let clean = sanitize_file_name(&name);
    let stem = match clean.strip_suffix(ext) {
        Some("") | None => fallback,
        Some(stem) => stem,
    };
    for n in 1.. {
        let candidate = if n == 1 {
            format!("{stem}{ext}")
        } else {
            format!("{stem}-{n}{ext}")
        };
        let target = assets_dir.join(&candidate);
        match std::fs::read(&target) {
            Ok(existing) if existing == bytes => return Ok(candidate),
            Ok(_) => continue,
            Err(_) => {
                std::fs::write(&target, &bytes).map_err(|e| {
                    tf!(
                        "Could not copy {name}: {e}",
                        "No se pudo copiar {name}: {e}"
                    )
                })?;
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
    let lower = last.to_ascii_lowercase();
    let stem = if lower.ends_with(".png") || lower.ends_with(".glb") {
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
    let base = if base.is_empty() {
        t("element", "elemento")
    } else {
        base
    };
    if world.element(base).is_none() {
        return base.to_string();
    }
    (2..)
        .map(|n| format!("{base}{n}"))
        .find(|name| world.element(name).is_none())
        .expect("unbounded range always yields a free name")
}

/// A new element showing the 3D model `info`, with a body of the model's size (in scene
/// units). Models far too big or small for a game scene become 1 unit tall instead.
pub fn element_for_model(info: &AssetInfo, name: String, mode: SceneMode) -> ElementDef {
    let size = info.model.as_ref().map_or([1.0; 3], |m| m.size);
    let tallest = size.iter().copied().fold(0.0f32, f32::max);
    let scale = if (0.05..=100.0).contains(&tallest) {
        1.0
    } else if size[1] > 0.0 {
        1.0 / size[1]
    } else if tallest > 0.0 {
        1.0 / tallest
    } else {
        1.0
    };
    let [x, y, z] = size.map(|v| (v * scale).max(0.05));
    let shape = match mode {
        SceneMode::D3 => Shape::Box {
            size: glam::Vec3::new(x, y, z),
        },
        SceneMode::D2 => Shape::Rect {
            size: glam::Vec2::new(x, y),
        },
    };
    let mut def = ElementDef::new(name, shape);
    def.has_collider = true;
    def.model = Some(ModelRef::new(info.file.clone()));
    def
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

/// The images, models and sounds of the scene's `assets/` folder, re-scanned at most once per second, with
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
        self.files = self.dir.as_deref().map(list_assets).unwrap_or_default();
        self.last_scan = Some(Instant::now());
    }

    /// Every image, model and sound, sorted by path.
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
        if !file.to_ascii_lowercase().ends_with(".png") {
            return None;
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

/// Native file dialogs (import, scene open). Runs off the UI thread (except on macOS, which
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
                .set_title(t(
                    "Import images, 3D models or sounds",
                    "Importar imágenes, modelos 3D o sonidos",
                ))
                .add_filter(
                    t(
                        "PNG images, 3D models (.glb) and sounds (.ogg, .wav)",
                        "Imágenes PNG, modelos 3D (.glb) y sonidos (.ogg, .wav)",
                    ),
                    &["png", "PNG", "glb", "GLB", "ogg", "OGG", "wav", "WAV"],
                )
                .pick_files()
                .unwrap_or_default()
        });
    }

    /// Native "open file" dialog for one scene file, starting in `start_dir` when given.
    pub fn open_scene_file(&mut self, start_dir: Option<PathBuf>) {
        self.spawn(move || {
            let mut dialog = rfd::FileDialog::new()
                .set_title(t("Open scene", "Abrir escena"))
                .add_filter(
                    t("Orbit Engine scenes", "Escenas de Orbit Engine"),
                    &["dsl", "DSL"],
                );
            if let Some(dir) = start_dir {
                dialog = dialog.set_directory(dir);
            }
            dialog.pick_file().into_iter().collect()
        });
    }

    /// Native "open file" dialog for the icon of an exported game.
    pub fn open_icon(&mut self) {
        self.spawn(|| {
            rfd::FileDialog::new()
                .set_title(t("Choose the game's icon", "Elige el icono del juego"))
                .add_filter(t("PNG images", "Imágenes PNG"), &["png", "PNG"])
                .pick_file()
                .into_iter()
                .collect()
        });
    }

    /// Native dialog to choose where an exported game goes.
    pub fn open_folder(&mut self) {
        self.spawn(|| {
            rfd::FileDialog::new()
                .set_title(t("Choose a folder", "Elige una carpeta"))
                .pick_folder()
                .into_iter()
                .collect()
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
    use motor_core::assets::AssetKind;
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
        let name = import_asset(&file, &dst).unwrap();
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
        assert_eq!(import_asset(&a, &dst).unwrap(), "a.png");
        assert_eq!(import_asset(&a, &dst).unwrap(), "a.png");
        write_png(&a, 4, 4, [0, 255, 0, 255]);
        assert_eq!(import_asset(&a, &dst).unwrap(), "a-2.png");
        write_png(&a, 4, 4, [0, 0, 255, 255]);
        assert_eq!(import_asset(&a, &dst).unwrap(), "a-3.png");
    }

    /// A JSON-only GLB whose single mesh spans `size` (enough for `glb_info`).
    pub(crate) fn sized_glb(size: [f32; 3]) -> Vec<u8> {
        let mut json = format!(
            r#"{{"asset":{{"version":"2.0"}},"accessors":[{{"min":[0,0,0],"max":[{},{},{}]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0}}}}]}}],"nodes":[{{"mesh":0}}]}}"#,
            size[0], size[1], size[2]
        )
        .into_bytes();
        while json.len() % 4 != 0 {
            json.push(b' ');
        }
        let mut out = b"glTF".to_vec();
        out.extend(2u32.to_le_bytes());
        out.extend(((20 + json.len()) as u32).to_le_bytes());
        out.extend((json.len() as u32).to_le_bytes());
        out.extend(b"JSON");
        out.extend(json);
        out
    }

    #[test]
    fn import_accepts_glb_models_and_lists_them() {
        let src = temp_dir("glb-src");
        let dst = temp_dir("glb-dst");
        std::fs::write(src.join("Casa Grande.GLB"), sized_glb([2.0, 1.5, 1.0])).unwrap();
        std::fs::write(src.join("roto.glb"), b"no").unwrap();
        assert_eq!(
            import_asset(&src.join("Casa Grande.GLB"), &dst).unwrap(),
            "Casa_Grande.glb"
        );
        let err = import_asset(&src.join("roto.glb"), &dst).unwrap_err();
        assert!(err.contains("no es un modelo 3D válido"), "{err}");

        let mut lib = AssetLibrary::default();
        lib.set_dir(Some(dst));
        lib.rescan();
        let files = lib.files();
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].file, "Casa_Grande.glb");
        assert_eq!(files[0].kind, AssetKind::Model);
        assert!(files[0].model.is_some());
    }

    #[test]
    fn element_for_model_uses_the_models_proportions() {
        let info = AssetInfo {
            file: "casa.glb".into(),
            kind: motor_core::assets::AssetKind::Model,
            model: Some(motor_core::assets::GlbInfo {
                meshes: 2,
                size: [2.2, 1.5, 1.2],
                ..Default::default()
            }),
            ..AssetInfo::default()
        };
        let d = element_for_model(&info, "casa".into(), SceneMode::D3);
        assert_eq!(
            motor_core::format_def(&d),
            "def casa @box(2.2,1.5,1.2) mdl(casa.glb) +col"
        );
        let d = element_for_model(&info, "casa".into(), SceneMode::D2);
        assert_eq!(
            motor_core::format_def(&d),
            "def casa @rect(2.2,1.5) mdl(casa.glb) +col"
        );
        // Huge models (e.g. authored in millimetres) become 1 unit tall.
        let huge = AssetInfo {
            model: Some(motor_core::assets::GlbInfo {
                size: [4000.0, 2000.0, 1000.0],
                ..Default::default()
            }),
            ..info.clone()
        };
        let d = element_for_model(&huge, "torre".into(), SceneMode::D3);
        assert_eq!(
            d.shape,
            Shape::Box {
                size: glam::Vec3::new(2.0, 1.0, 0.5)
            }
        );
        let w = World::default();
        assert_eq!(element_name_for_file("sub/Barco.glb", &w), "Barco");
    }

    #[test]
    fn imports_sounds() {
        let dir = temp_dir("sounds");
        let assets = dir.join("assets");
        let ogg = include_bytes!("../../motor-core/tests/data/tone.ogg");
        let mut wav = b"RIFF\0\0\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav.extend(b"\x40\x1f\0\0\x80\x3e\0\0\x02\0\x10\0data\x04\0\0\0\x01\0\x02\0");
        let import = |name: &str, bytes: &[u8]| {
            std::fs::write(dir.join(name), bytes).unwrap();
            import_asset(&dir.join(name), &assets)
        };

        let name = import("Mi Salto (1).WAV", &wav).unwrap();
        assert_eq!(name, "Mi_Salto__1_.wav");
        assert_eq!(import("Mi Salto (1).WAV", &wav).unwrap(), name);
        *wav.last_mut().unwrap() = 1;
        let other = import("Mi Salto (1).WAV", &wav).unwrap();
        assert_eq!(other, "Mi_Salto__1_-2.wav");
        assert_eq!(import("Tema.OGG", ogg).unwrap(), "Tema.ogg");

        assert_eq!(
            import("a.mp3", b"x").unwrap_err(),
            "Solo se pueden importar imágenes PNG, modelos 3D .glb o sonidos .ogg y .wav (a.mp3)"
        );
        let mut opus = ogg.to_vec();
        opus[28..36].copy_from_slice(b"OpusHead");
        assert_eq!(
            import("tema.ogg", &opus).unwrap_err(),
            "tema.ogg no se puede usar: guárdalo como .wav o como .ogg (Vorbis)"
        );
        wav[20] = 2; // ADPCM
        assert_eq!(
            import("tema.wav", &wav).unwrap_err(),
            "tema.wav no se puede usar: guárdalo como .wav o como .ogg (Vorbis)"
        );
    }

    #[test]
    fn import_rejects_non_png() {
        let src = temp_dir("reject-src");
        let dst = temp_dir("reject-dst");
        std::fs::write(src.join("x.jpg"), "jpeg?").unwrap();
        std::fs::write(src.join("fake.png"), "not an image").unwrap();
        let err = import_asset(&src.join("x.jpg"), &dst).unwrap_err();
        assert!(err.contains("PNG") && err.contains(".glb"), "{err}");
        let err = import_asset(&src.join("fake.png"), &dst).unwrap_err();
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
