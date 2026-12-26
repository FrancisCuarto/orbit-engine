//! `exportar.orbit`: how a game is presented when it is exported. It lives next to the scenes, is
//! written the first time the game is exported, and travels inside the exported game.

/// Name of the file, in the folder of the game's scenes.
pub const EXPORT_FILE: &str = "exportar.orbit";
/// The game's icon, next to it.
pub const EXPORT_ICON: &str = "exportar.png";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct ExportInfo {
    /// The game's name as people see it: any text in one line.
    pub title: String,
    /// Tells this game from others with the same name (saved games, macOS bundle). Kept between
    /// versions.
    pub id: String,
}

/// Parses `title <text>` and `id <letters and digits>` lines, `#` comments.
pub fn parse_export_info(src: &str) -> Result<ExportInfo, String> {
    let mut info = ExportInfo::default();
    for (i, raw) in src.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        let value = value.trim().to_string();
        match key {
            "title" if !value.is_empty() => info.title = value,
            "id" if !value.is_empty() && value.chars().all(|c| c.is_ascii_alphanumeric()) => {
                info.id = value;
            }
            _ => {
                return Err(format!(
                    "{EXPORT_FILE} line {}: expected 'title <text>' or 'id <letters and digits>'",
                    i + 1
                ))
            }
        }
    }
    if info.title.is_empty() || info.id.is_empty() {
        return Err(format!("{EXPORT_FILE} needs a 'title' and an 'id' line"));
    }
    Ok(info)
}

pub fn serialize_export_info(info: &ExportInfo) -> String {
    format!("title {}\nid {}\n", info.title, info.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_rejects_what_it_cannot_read() {
        let info = ExportInfo {
            title: "Nova: ¡el viaje! = 冒険 #1".into(),
            id: "a1B2".into(),
        };
        assert_eq!(parse_export_info(&serialize_export_info(&info)), Ok(info));
        for bad in [
            "",
            "title x",
            "id a1",
            "title\nid a",
            "title x\nid ../a",
            "size 3",
        ] {
            assert!(parse_export_info(bad).is_err(), "{bad:?}");
        }
    }
}
