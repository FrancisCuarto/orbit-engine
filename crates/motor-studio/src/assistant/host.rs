//! Running the AI's tools on the open scene, on Studio's main thread.

use std::path::PathBuf;

use motor_agent::ToolOutcome;
use motor_core::project::SceneSource;
use motor_core::World;
use serde_json::Value;

use crate::edit::EditSession;
use crate::i18n::t;

/// What only Studio can provide to the tools.
pub trait StudioTools {
    /// The scene as the person sees it (or from a named `cam`), as an 800×600 PNG.
    fn capture(&mut self, world: &World, camera: Option<&str>) -> Result<Vec<u8>, String>;
    /// The open scene's `assets/` folder, if the scene has been saved.
    fn assets_dir(&self) -> Option<PathBuf>;
    /// The folder that holds the person's notes (next to the scene).
    fn feedback_dir(&self) -> Option<PathBuf>;
    /// The other scenes of the game (the scene's folder), so play-tests follow `goto`.
    fn scenes(&self) -> Option<&dyn SceneSource> {
        None
    }
    /// The open scene's file stem (without `.dsl`), so play-tests can `save` and `load`.
    fn scene_name(&self) -> Option<String> {
        None
    }
}

/// Runs one of the assistant's tools. Scene changes go through the reply's undo group; tests
/// of the level run on a copy; notes are read and never deleted.
pub fn execute_tool(
    name: &str,
    input: &Value,
    session: &mut EditSession,
    tools: &mut dyn StudioTools,
) -> ToolOutcome {
    let result = match name {
        "get_dsl_slice" => Ok(motor_tools::get_dsl_slice(session.world(), input)),
        "apply_patch" => motor_tools::require_str(input, "patch_str").and_then(|patch| {
            session
                .group_apply(patch)
                .map_err(|e| format!("patch error: {e}"))
        }),
        "simulate" => {
            let scene = tools.scene_name();
            motor_tools::simulate(session.world(), input, tools.scenes(), scene.as_deref()).map(
                |report| {
                    let dir = tools.assets_dir();
                    report.text + &motor_tools::missing_sounds_note(session.world(), dir.as_deref())
                },
            )
        }
        "get_entity" => motor_tools::get_entity(session.world(), input),
        "probe_spatial" => Ok(motor_tools::probe(session.world())),
        "list_assets" => Ok(match tools.assets_dir() {
            Some(dir) => motor_tools::list_assets(&dir),
            None => "0 assets: the scene has not been saved yet, so it has no assets/ folder."
                .to_string(),
        }),
        "make_model" => {
            let Some(dir) = tools.assets_dir() else {
                return error(format!(
                    "the scene has not been saved yet, so it has no assets/ folder: ask the \
                     person to save it ({}) first",
                    t("Save", "Guardar")
                ));
            };
            return match motor_tools::make_model(&dir, input, motor_tools::find_sculta().as_deref())
            {
                Ok(made) => ToolOutcome {
                    text: made.text,
                    image_png: made.preview_png,
                    is_error: false,
                },
                Err(e) => error(e),
            };
        }
        "get_feedback" => match tools.feedback_dir() {
            Some(dir) => motor_tools::read_feedback(&dir, false),
            None => Ok("feedback: none".to_string()),
        },
        "capture_frame" => {
            let camera = match input.get("camera") {
                None | Some(Value::Null) => None,
                Some(Value::String(id)) => Some(id.as_str()),
                Some(_) => return error("camera must be a string".to_string()),
            };
            return match tools.capture(session.world(), camera) {
                Ok(png) => ToolOutcome {
                    text: match camera {
                        Some(id) => format!("The scene from camera '{id}' (800x600)."),
                        None => "The scene as the person sees it in Studio (800x600).".to_string(),
                    },
                    image_png: Some(png),
                    is_error: false,
                },
                Err(e) => error(format!("capture failed: {e}")),
            };
        }
        other => Err(format!("unknown tool '{other}'")),
    };
    match result {
        Ok(text) => ToolOutcome {
            text,
            image_png: None,
            is_error: false,
        },
        Err(text) => error(text),
    }
}

fn error(text: String) -> ToolOutcome {
    ToolOutcome {
        text,
        image_png: None,
        is_error: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::parse_dsl;
    use motor_core::project::MemSource;
    use serde_json::json;

    struct Folder {
        src: MemSource,
        scene: Option<String>,
        last_camera: Option<String>,
    }

    impl StudioTools for Folder {
        fn capture(&mut self, _world: &World, camera: Option<&str>) -> Result<Vec<u8>, String> {
            self.last_camera = camera.map(str::to_string);
            Err("no GPU".into())
        }
        fn assets_dir(&self) -> Option<PathBuf> {
            None
        }
        fn feedback_dir(&self) -> Option<PathBuf> {
            None
        }
        fn scenes(&self) -> Option<&dyn SceneSource> {
            Some(&self.src)
        }
        fn scene_name(&self) -> Option<String> {
            self.scene.clone()
        }
    }

    #[test]
    fn assistant_play_tests_follow_goto() {
        let a = "scene a mode=2d\non start -> goto(b)";
        let mut tools = Folder {
            src: MemSource {
                scenes: vec![("a".into(), a.into()), ("b".into(), "scene b".into())],
                keep: vec![],
                autosave: false,
            },
            scene: Some("a".into()),
            last_camera: None,
        };
        let mut session = EditSession::new(parse_dsl(a).unwrap());
        let out = execute_tool("simulate", &json!({"ticks": 3}), &mut session, &mut tools);
        assert!(out.text.contains("scene(b)"), "{}", out.text);
        assert_eq!(
            session.world().config.name,
            "a",
            "the scene itself never changes"
        );
    }

    #[test]
    fn assistant_play_tests_save_and_load_in_memory() {
        let a = "scene a mode=2d\non start -> save\non timer(0.1) -> load";
        let mut tools = Folder {
            src: MemSource {
                scenes: vec![("a".into(), a.into())],
                keep: vec![],
                autosave: false,
            },
            scene: Some("a".into()),
            last_camera: None,
        };
        let mut session = EditSession::new(parse_dsl(a).unwrap());
        let out = execute_tool("simulate", &json!({"ticks": 10}), &mut session, &mut tools);
        assert!(!out.is_error, "{}", out.text);
        assert!(out.text.contains("saved(1)"), "{}", out.text);
        assert!(out.text.contains("loaded(1 a)"), "{}", out.text);
    }

    #[test]
    fn assistant_capture_frame_forwards_camera() {
        let mut tools = Folder {
            src: MemSource {
                scenes: vec![],
                keep: vec![],
                autosave: false,
            },
            scene: None,
            last_camera: None,
        };
        let mut session = EditSession::new(parse_dsl("scene a mode=3d").unwrap());
        let _ = execute_tool(
            "capture_frame",
            &json!({"camera": "faro"}),
            &mut session,
            &mut tools,
        );
        assert_eq!(tools.last_camera.as_deref(), Some("faro"));
        let _ = execute_tool("capture_frame", &json!({}), &mut session, &mut tools);
        assert_eq!(tools.last_camera, None);
    }
}
