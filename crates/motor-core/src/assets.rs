//! Image assets referenced from the DSL (`img(...)`), stored in the scene's `assets/` folder.

use std::path::Path;

/// A PNG found in `assets/`. `width == height == 0` means the file is not a valid PNG.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AssetInfo {
    /// Path relative to `assets/`, with `/` separators (what `img(...)` expects).
    pub file: String,
    pub width: u32,
    pub height: u32,
}

impl AssetInfo {
    pub fn is_valid(&self) -> bool {
        self.width > 0 && self.height > 0
    }
}

/// Width and height from a PNG header (signature + `IHDR`), without decoding the image.
pub fn png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const SIGNATURE: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    if bytes.len() < 24 || bytes[..8] != SIGNATURE || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let w = u32::from_be_bytes(bytes[16..20].try_into().ok()?);
    let h = u32::from_be_bytes(bytes[20..24].try_into().ok()?);
    (w > 0 && h > 0).then_some((w, h))
}

/// Every `.png` (any case) under `dir`, recursively, sorted by path. A missing folder is
/// simply empty.
pub fn list_png_assets(dir: &Path) -> Vec<AssetInfo> {
    let mut out = Vec::new();
    collect_pngs(dir, "", &mut out);
    out.sort_by(|a, b| a.file.cmp(&b.file));
    out
}

fn collect_pngs(dir: &Path, prefix: &str, out: &mut Vec<AssetInfo>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = format!("{prefix}{name}");
        let path = entry.path();
        if path.is_dir() {
            collect_pngs(&path, &format!("{rel}/"), out);
        } else if name.to_ascii_lowercase().ends_with(".png") {
            let (width, height) = read_header(&path).unwrap_or((0, 0));
            out.push(AssetInfo {
                file: rel,
                width,
                height,
            });
        }
    }
}

fn read_header(path: &Path) -> Option<(u32, u32)> {
    use std::io::Read;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    png_dimensions(&head)
}

/// Checks that `file` is a safe `.png` path relative to `assets/`: no `..` segments, no
/// absolute path, no `\` or `:`, no whitespace or parentheses (they would break the DSL).
pub fn validate_asset_path(file: &str) -> Result<(), String> {
    if file.is_empty() {
        return Err("img(...) needs a file name, e.g. img(heroe.png)".to_string());
    }
    if file
        .chars()
        .any(|c| c.is_whitespace() || matches!(c, '(' | ')' | '\\' | ':'))
    {
        return Err(format!(
            "invalid image path '{file}': no spaces, parentheses, '\\\\' or ':'"
        ));
    }
    if file.starts_with('/') || file.split('/').any(|seg| seg == ".." || seg.is_empty()) {
        return Err(format!(
            "image path '{file}' must be relative to assets/ (no '..' or leading '/')"
        ));
    }
    if !file.to_ascii_lowercase().ends_with(".png") {
        return Err(format!("'{file}': only .png images are supported"));
    }
    Ok(())
}
