//! Studio's two languages. Every text is written in both, side by side, where it is used:
//! `t("Save", "Guardar")`, `tf!("Saved: {}", "Guardado: {}", path)`.
//!
//! The first time, Studio follows the computer's language: Spanish if it is in Spanish,
//! English otherwise. A choice made in the top bar is remembered in `studio.json`.

use std::path::{Path, PathBuf};

pub use motor_agent::Lang;
use serde::{Deserialize, Serialize};

/// A text in English and Spanish, for constants.
#[derive(Debug, Clone, Copy)]
pub struct Tr(pub &'static str, pub &'static str);

impl Tr {
    pub fn get(self) -> &'static str {
        match lang() {
            Lang::En => self.0,
            Lang::Es => self.1,
        }
    }
}

pub fn t(en: &'static str, es: &'static str) -> &'static str {
    Tr(en, es).get()
}

/// `format!` with the text in English and Spanish.
macro_rules! tf {
    ($en:literal, $es:literal $($args:tt)*) => {
        match $crate::i18n::lang() {
            $crate::i18n::Lang::En => format!($en $($args)*),
            $crate::i18n::Lang::Es => format!($es $($args)*),
        }
    };
}
pub(crate) use tf;

#[cfg(not(test))]
mod current {
    use super::Lang;
    use std::sync::atomic::{AtomicBool, Ordering};

    static SPANISH: AtomicBool = AtomicBool::new(false);

    pub fn lang() -> Lang {
        if SPANISH.load(Ordering::Relaxed) {
            Lang::Es
        } else {
            Lang::En
        }
    }

    pub fn set_lang(lang: Lang) {
        SPANISH.store(lang == Lang::Es, Ordering::Relaxed);
    }
}

/// Tests run in parallel, so each has its own language. They start in Spanish.
#[cfg(test)]
mod current {
    use super::Lang;
    use std::cell::Cell;

    thread_local!(static LANG: Cell<Lang> = const { Cell::new(Lang::Es) });

    pub fn lang() -> Lang {
        LANG.get()
    }

    pub fn set_lang(lang: Lang) {
        LANG.set(lang);
    }
}

pub use current::{lang, set_lang};

#[derive(Serialize, Deserialize)]
struct Preferences {
    /// "en" or "es".
    language: String,
}

fn code(lang: Lang) -> &'static str {
    match lang {
        Lang::En => "en",
        Lang::Es => "es",
    }
}

/// The language of a code or system locale such as `es-AR` or `es_ES.UTF-8`.
fn from_locale(locale: &str) -> Lang {
    let language = locale.split(['-', '_', '.']).next().unwrap_or_default();
    if language.eq_ignore_ascii_case("es") {
        Lang::Es
    } else {
        Lang::En
    }
}

/// `<settings folder>/OrbitEngine/studio.json`; `None` in tests.
fn preferences_path() -> Option<PathBuf> {
    if cfg!(test) {
        return None;
    }
    dirs::config_dir().map(|dir| dir.join("OrbitEngine").join("studio.json"))
}

fn load(path: &Path) -> Option<Lang> {
    let text = std::fs::read_to_string(path).ok()?;
    let saved: Preferences = serde_json::from_str(&text).ok()?;
    Some(from_locale(&saved.language))
}

fn save(path: &Path, lang: Lang) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = serde_json::to_string(&Preferences {
        language: code(lang).to_string(),
    })?;
    std::fs::write(path, text)
}

/// The saved choice, or else the computer's language.
pub fn init() {
    let saved = preferences_path().and_then(|path| load(&path));
    set_lang(saved.unwrap_or_else(|| {
        sys_locale::get_locale().map_or(Lang::En, |locale| from_locale(&locale))
    }));
}

/// Switches the language now and remembers it.
pub fn choose(lang: Lang) -> std::io::Result<()> {
    set_lang(lang);
    preferences_path().map_or(Ok(()), |path| save(&path, lang))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_the_system_language() {
        for spanish in ["es", "es-AR", "es_ES.UTF-8", "ES"] {
            assert_eq!(from_locale(spanish), Lang::Es, "{spanish}");
        }
        for other in ["en-US", "C", "", "est", "eu_ES.UTF-8", "pt-BR"] {
            assert_eq!(from_locale(other), Lang::En, "{other}");
        }
    }

    #[test]
    fn texts_follow_the_language() {
        let n = 2;
        assert_eq!(t("Save", "Guardar"), "Guardar");
        assert_eq!(tf!("{n} of {}", "{n} de {}", 3), "2 de 3");
        set_lang(Lang::En);
        assert_eq!(t("Save", "Guardar"), "Save");
        assert_eq!(tf!("{n} of {}", "{n} de {}", 3), "2 of 3");
    }

    #[test]
    fn the_choice_is_remembered() {
        let dir = std::env::temp_dir().join(format!("orbit-lang-{}", std::process::id()));
        let path = dir.join("OrbitEngine").join("studio.json");
        assert_eq!(load(&path), None);
        save(&path, Lang::Es).unwrap();
        assert_eq!(load(&path), Some(Lang::Es));
        save(&path, Lang::En).unwrap();
        assert_eq!(load(&path), Some(Lang::En));
        std::fs::write(&path, "nope").unwrap();
        assert_eq!(load(&path), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
