//! Image assets referenced from the DSL (`img(...)`), stored in the scene's `assets/` folder.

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
