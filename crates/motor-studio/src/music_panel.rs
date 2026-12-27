//! "Música" in the Escena panel: the scene's music and its volume. Every change is a `scene`
//! patch, so it can be undone.

use egui::RichText;
use motor_core::assets::AssetKind;
use motor_core::Sound;

use crate::asset_library::AssetInfo;
use crate::edit::EditSession;
use crate::i18n::t;
use crate::patches::music_patch;
use crate::widgets::{sound_picker, volume_slider, Change, Listen};

pub fn ui(
    ui: &mut egui::Ui,
    session: &mut EditSession,
    status: &mut String,
    files: &[AssetInfo],
    listen: &Listen,
) {
    ui.label(RichText::new(t("Music", "Música")).strong());
    let music = session.world().config.music.clone();
    if music.is_none() && !files.iter().any(|f| f.kind == AssetKind::Sound) {
        ui.weak(t(
            "Import an .ogg or .wav sound in the Elements tab",
            "Importa un sonido .ogg o .wav en la pestaña Elementos",
        ));
        return;
    }
    let can_edit = session.can_edit();
    let vol = music.as_ref().map_or(1.0, |m| m.vol);
    let current = music.as_ref().map(|m| m.file.as_str());
    let mut result = Ok(String::new());
    if let Some(file) = sound_picker(ui, can_edit, "music", current, vol, files, listen) {
        let picked = file.map(|file| Sound { file, vol });
        result = session.apply(&music_patch(picked.as_ref()));
    } else if let Some(mut music) = music {
        let slider = ui.add_enabled_ui(can_edit, |ui| volume_slider(ui, &mut music.vol));
        if slider.inner != Change::None {
            result = session.preview(&music_patch(Some(&music)));
        }
    }
    if let Err(err) = result {
        *status = err;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;

    #[test]
    fn music_patch_roundtrip() {
        let mut session = EditSession::new(parse_dsl("scene a mode=2d").unwrap());
        let mut music = Sound {
            file: "a.ogg".to_string(),
            vol: 1.0,
        };
        session.apply(&music_patch(Some(&music))).unwrap();
        assert_eq!(session.world().config.music, Some(music.clone()));

        for vol in [0.9, 0.7, 0.55] {
            music.vol = vol;
            session.preview(&music_patch(Some(&music))).unwrap();
        }
        session.commit_preview();
        assert_eq!(session.world().config.music, Some(music.clone()));
        assert!(session.undo());
        assert_eq!(session.world().config.music.as_ref().unwrap().vol, 1.0);
        assert!(session.redo());

        session.apply(&music_patch(None)).unwrap();
        assert_eq!(session.world().config.music, None);
        assert!(session.undo());
        assert_eq!(session.world().config.music, Some(music));
    }
}
