//! Scene editing session: every edit is a DSL patch, with undo/redo and a Play snapshot.

use motor_core::{apply_patch_sharing_in, World, DEFAULT_LIBRARY};

use crate::i18n::Tr;

const PLAYING_MSG: Tr = Tr(
    "stop the game (Reset) to edit",
    "detén el juego (Reset) para editar",
);
const GROUP_MSG: Tr = Tr(
    "wait for the assistant to finish",
    "espera a que el asistente termine",
);
const NO_GROUP_MSG: Tr = Tr(
    "no assistant change is in progress",
    "no hay un cambio del asistente en curso",
);

/// Marks the undo steps made by one assistant reply.
pub type StepTag = u64;

/// A scene to go back (or forward) to, and which assistant reply made the change.
#[derive(Debug, Clone)]
struct Step {
    world: World,
    tag: Option<StepTag>,
}

/// An assistant reply in progress: its edits become one undo step when it ends.
#[derive(Debug, Clone)]
struct Group {
    tag: StepTag,
    base: World,
}

/// Owns the scene being edited. Edits go through [`apply_patch_sharing_in`]; each successful edit
/// stores the previous scene for undo. While a Play session is active, edits are blocked
/// and [`EditSession::reset_play`] restores the scene as it was before Play.
#[derive(Debug, Clone)]
pub struct EditSession {
    world: World,
    undo: Vec<Step>,
    redo: Vec<Step>,
    preview_base: Option<World>,
    play_snapshot: Option<World>,
    group: Option<Group>,
    dirty: bool,
    /// Where `share` puts the elements of a scene that shares none yet.
    shared_file: &'static str,
}

impl EditSession {
    pub const MAX_HISTORY: usize = 100;

    pub fn new(world: World) -> Self {
        Self {
            world,
            undo: Vec::new(),
            redo: Vec::new(),
            preview_base: None,
            play_snapshot: None,
            group: None,
            dirty: false,
            shared_file: DEFAULT_LIBRARY,
        }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// Direct access for the simulation loop. Not recorded in history.
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    /// Applies `patch` as one undoable step (after committing any pending preview).
    pub fn apply(&mut self, patch: &str) -> Result<String, String> {
        if self.is_grouping() {
            return Err(GROUP_MSG.get().to_string());
        }
        if !self.can_edit() {
            return Err(PLAYING_MSG.get().to_string());
        }
        self.commit_preview();
        let before = self.world.clone();
        let summary = apply_patch_sharing_in(&mut self.world, patch, self.shared_file)
            .map_err(|e| e.to_string())?;
        self.push_undo(before, None);
        Ok(summary)
    }

    /// Applies `patch` without creating a history step; consecutive previews collapse into
    /// one step when [`EditSession::commit_preview`] is called (e.g. while dragging a value).
    /// Each preview starts from the scene as it was before the drag, so intermediate values
    /// never leak into the result (an element dragged through a copy's own size must not
    /// swallow that copy's difference).
    pub fn preview(&mut self, patch: &str) -> Result<String, String> {
        if self.is_grouping() {
            return Err(GROUP_MSG.get().to_string());
        }
        if !self.can_edit() {
            return Err(PLAYING_MSG.get().to_string());
        }
        let mut next = self
            .preview_base
            .clone()
            .unwrap_or_else(|| self.world.clone());
        let summary = apply_patch_sharing_in(&mut next, patch, self.shared_file)
            .map_err(|e| e.to_string())?;
        let before = std::mem::replace(&mut self.world, next);
        if self.preview_base.is_none() {
            self.preview_base = Some(before);
        }
        Ok(summary)
    }

    pub fn commit_preview(&mut self) {
        if let Some(base) = self.preview_base.take() {
            self.push_undo(base, None);
        }
    }

    pub fn undo(&mut self) -> bool {
        if !self.can_edit() || self.is_grouping() {
            return false;
        }
        self.commit_preview();
        let Some(prev) = self.undo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.world, prev.world);
        self.redo.push(Step {
            world: current,
            tag: prev.tag,
        });
        self.dirty = true;
        true
    }

    pub fn redo(&mut self) -> bool {
        if !self.can_edit() || self.is_grouping() {
            return false;
        }
        let Some(next) = self.redo.pop() else {
            return false;
        };
        let current = std::mem::replace(&mut self.world, next.world);
        self.undo.push(Step {
            world: current,
            tag: next.tag,
        });
        self.dirty = true;
        true
    }

    /// Starts collecting an assistant reply's edits into one undo step. While a group is
    /// open, manual edits, undo and redo are refused so the two never mix.
    pub fn begin_group(&mut self, tag: StepTag) {
        if self.group.is_some() {
            return;
        }
        self.commit_preview();
        self.group = Some(Group {
            tag,
            base: self.world.clone(),
        });
    }

    /// Applies an assistant patch inside the open group (atomic, like [`EditSession::apply`]).
    pub fn group_apply(&mut self, patch: &str) -> Result<String, String> {
        if self.group.is_none() {
            return Err(NO_GROUP_MSG.get().to_string());
        }
        if !self.can_edit() {
            return Err(PLAYING_MSG.get().to_string());
        }
        apply_patch_sharing_in(&mut self.world, patch, self.shared_file).map_err(|e| e.to_string())
    }

    /// Closes the group. Returns true if it changed the scene (one tagged undo step added).
    pub fn end_group(&mut self) -> bool {
        let Some(group) = self.group.take() else {
            return false;
        };
        if group.base == self.world {
            return false;
        }
        self.push_undo(group.base, Some(group.tag));
        true
    }

    pub fn is_grouping(&self) -> bool {
        self.group.is_some()
    }

    /// The assistant reply that made the latest undo step, if any.
    pub fn last_step_tag(&self) -> Option<StepTag> {
        self.undo.last().and_then(|step| step.tag)
    }

    /// Undoes the latest step only if that assistant reply made it.
    pub fn undo_tagged(&mut self, tag: StepTag) -> bool {
        self.last_step_tag() == Some(tag) && self.undo()
    }

    pub fn can_edit(&self) -> bool {
        self.play_snapshot.is_none()
    }

    pub fn can_undo(&self) -> bool {
        self.can_edit()
            && !self.is_grouping()
            && (!self.undo.is_empty() || self.preview_base.is_some())
    }

    pub fn can_redo(&self) -> bool {
        self.can_edit() && !self.is_grouping() && !self.redo.is_empty()
    }

    /// Takes the pre-Play snapshot (once) so Reset can restore it.
    pub fn start_play(&mut self) {
        self.commit_preview();
        if self.play_snapshot.is_none() {
            self.play_snapshot = Some(self.world.clone());
        }
    }

    pub fn reset_play(&mut self) {
        if let Some(snapshot) = self.play_snapshot.take() {
            self.world = snapshot;
        }
    }

    pub fn is_play_session(&self) -> bool {
        self.play_snapshot.is_some()
    }

    /// The scene that should be written to disk: the pre-Play snapshot during a Play session.
    pub fn scene_to_save(&self) -> &World {
        self.play_snapshot.as_ref().unwrap_or(&self.world)
    }

    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    pub fn is_dirty(&self) -> bool {
        self.dirty || self.preview_base.is_some()
    }

    /// Replaces the scene with a freshly loaded one: new baseline, no history, not dirty.
    pub fn replace_world(&mut self, world: World) {
        let shared_file = self.shared_file;
        *self = Self::new(world);
        self.shared_file = shared_file;
    }

    pub fn shared_file(&self) -> &'static str {
        self.shared_file
    }

    pub fn set_shared_file(&mut self, file: &'static str) {
        self.shared_file = file;
    }

    fn push_undo(&mut self, before: World, tag: Option<StepTag>) {
        self.undo.push(Step { world: before, tag });
        if self.undo.len() > Self::MAX_HISTORY {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.dirty = true;
    }
}

/// Returns `selected` only if that entity still exists.
pub fn valid_selection(world: &World, selected: Option<&str>) -> Option<String> {
    selected
        .filter(|id| world.get_entity(id).is_some())
        .map(str::to_string)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadAction {
    Nothing,
    Reload,
    AskUser,
}

/// Decides what to do when the scene file may have changed on disk.
pub fn reload_action(disk_changed: bool, dirty: bool) -> ReloadAction {
    match (disk_changed, dirty) {
        (false, _) => ReloadAction::Nothing,
        (true, false) => ReloadAction::Reload,
        (true, true) => ReloadAction::AskUser,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use motor_core::{format_shape, parse_dsl, World};

    fn base() -> World {
        parse_dsl("scene t\ne a @box(1,1,1) at(0,0,0)").unwrap()
    }

    fn x(s: &EditSession) -> f32 {
        s.world().get_entity("a").unwrap().transform.pos.x
    }

    fn has(s: &EditSession, id: &str) -> bool {
        s.world().get_entity(id).is_some()
    }

    #[test]
    fn a_group_is_one_undo_step() {
        let mut s = EditSession::new(base());
        s.begin_group(1);
        assert!(s.is_grouping());
        for id in ["b", "c", "d"] {
            s.group_apply(&format!("e {id} @box(1,1,1) at(1,0,0)"))
                .unwrap();
        }
        assert!(s.end_group());
        assert!(!s.is_grouping());
        assert!(s.is_dirty());
        assert_eq!(s.last_step_tag(), Some(1));

        assert!(s.undo());
        assert!(!has(&s, "b") && !has(&s, "c") && !has(&s, "d"));
        assert!(!s.can_undo(), "the whole group was a single step");
        assert!(s.redo());
        assert!(has(&s, "b") && has(&s, "c") && has(&s, "d"));
    }

    #[test]
    fn a_group_without_changes_adds_no_step() {
        let mut s = EditSession::new(base());
        s.begin_group(2);
        assert!(s.group_apply("e x @nope").is_err());
        assert!(!s.end_group());
        assert!(!s.can_undo());
        assert!(!s.is_dirty());
        assert_eq!(s.last_step_tag(), None);
    }

    #[test]
    fn manual_edits_and_undo_are_blocked_while_grouping() {
        let mut s = EditSession::new(base());
        s.apply("p a at(1,0,0)").unwrap();
        s.begin_group(3);
        assert_eq!(
            s.apply("p a at(5,0,0)").unwrap_err(),
            "espera a que el asistente termine"
        );
        assert!(s.preview("p a at(5,0,0)").is_err());
        assert!(!s.can_undo());
        assert!(!s.undo());
        assert!(!s.can_redo());
        assert_eq!(x(&s), 1.0);
        s.group_apply("p a at(2,0,0)").unwrap();
        assert!(s.end_group());
        assert_eq!(x(&s), 2.0);
        assert!(s.undo());
        assert_eq!(x(&s), 1.0, "undo goes back to before the group");
    }

    #[test]
    fn group_apply_needs_a_group_and_no_play() {
        let mut s = EditSession::new(base());
        assert!(s.group_apply("p a at(1,0,0)").is_err());
        s.start_play();
        s.begin_group(4);
        assert!(s.group_apply("p a at(1,0,0)").is_err());
        assert!(!s.end_group());
    }

    #[test]
    fn undo_tagged_only_undoes_the_latest_step() {
        let mut s = EditSession::new(base());
        s.begin_group(7);
        s.group_apply("e b @box(1,1,1) at(1,0,0)").unwrap();
        assert!(s.end_group());
        s.apply("p a at(3,0,0)").unwrap();
        assert_eq!(s.last_step_tag(), None);
        assert!(!s.undo_tagged(7));
        assert!(has(&s, "b"));

        assert!(s.undo());
        assert_eq!(s.last_step_tag(), Some(7));
        assert!(s.undo_tagged(7));
        assert!(!has(&s, "b"));
        assert!(!s.undo_tagged(7));
    }

    #[test]
    fn apply_then_undo_redo() {
        let mut s = EditSession::new(base());
        s.apply("p a at(1,0,0)").unwrap();
        assert_eq!(x(&s), 1.0);
        assert!(s.undo());
        assert_eq!(x(&s), 0.0);
        assert!(s.redo());
        assert_eq!(x(&s), 1.0);
        assert!(s.undo());
        assert!(!s.undo());
    }

    #[test]
    fn new_edit_clears_redo() {
        let mut s = EditSession::new(base());
        s.apply("p a at(1,0,0)").unwrap();
        s.undo();
        s.apply("p a at(2,0,0)").unwrap();
        assert!(!s.redo());
    }

    #[test]
    fn history_is_capped() {
        let mut s = EditSession::new(base());
        for i in 0..150 {
            s.apply(&format!("p a at({i},0,0)")).unwrap();
        }
        let mut undos = 0;
        while s.undo() {
            undos += 1;
        }
        assert_eq!(undos, EditSession::MAX_HISTORY);
    }

    #[test]
    fn failed_apply_does_not_touch_history() {
        let mut s = EditSession::new(base());
        assert!(s.apply("p nope at(0,0,0)").is_err());
        assert!(!s.is_dirty());
        assert!(!s.undo());
    }

    #[test]
    fn preview_counts_as_one_step() {
        let mut s = EditSession::new(base());
        s.preview("p a at(1,0,0)").unwrap();
        s.preview("p a at(2,0,0)").unwrap();
        s.commit_preview();
        assert_eq!(x(&s), 2.0);
        assert!(s.is_dirty());
        assert!(s.undo());
        assert_eq!(x(&s), 0.0);
        assert!(!s.undo());
    }

    #[test]
    fn dragging_an_element_keeps_a_copy_with_its_own_size() {
        let mut s = EditSession::new(
            parse_dsl("scene t mode=2d\ndef bat @rect(1,1)\ne b1 :bat at(0,0)\ne b2 :bat at(2,0) @rect(2,1)")
                .unwrap(),
        );
        // Dragging the element's width from 1 to 3 passes through b2's own width (2).
        for w in ["1.5", "2", "2.5", "3"] {
            s.preview(&format!("def bat @rect({w},1)")).unwrap();
        }
        s.commit_preview();
        let shape =
            |s: &EditSession, id: &str| format_shape(&s.world().get_entity(id).unwrap().shape);
        assert_eq!(
            shape(&s, "b1"),
            "@rect(3,1)",
            "plain copy follows the element"
        );
        assert_eq!(shape(&s, "b2"), "@rect(2,1)", "b2 keeps its own size");
        assert!(s.undo());
        assert_eq!(shape(&s, "b1"), "@rect(1,1)", "the whole drag is one step");
    }

    #[test]
    fn apply_commits_pending_preview_first() {
        let mut s = EditSession::new(base());
        s.preview("p a at(3,0,0)").unwrap();
        s.apply("p a rot(0,0,10)").unwrap();
        assert!(s.undo());
        assert_eq!(x(&s), 3.0, "the rot edit is undone on its own");
        assert!(s.undo());
        assert_eq!(x(&s), 0.0);
    }

    #[test]
    fn play_snapshot_and_reset() {
        let mut s = EditSession::new(base());
        s.start_play();
        s.world_mut().get_entity_mut("a").unwrap().transform.pos.x = 5.0;
        assert!(!s.can_edit());
        assert!(s.is_play_session());
        assert!(s.apply("p a at(1,0,0)").is_err());
        assert!(!s.undo());
        s.reset_play();
        assert_eq!(x(&s), 0.0);
        assert!(s.can_edit());
    }

    #[test]
    fn save_during_play_uses_pre_play_scene() {
        let mut s = EditSession::new(base());
        s.start_play();
        s.world_mut().get_entity_mut("a").unwrap().transform.pos.x = 5.0;
        let saved = s.scene_to_save();
        assert_eq!(saved.get_entity("a").unwrap().transform.pos.x, 0.0);
    }

    #[test]
    fn replace_world_clears_history() {
        let mut s = EditSession::new(base());
        s.apply("p a at(1,0,0)").unwrap();
        s.start_play();
        s.replace_world(base());
        assert!(!s.undo());
        assert!(!s.is_dirty());
        assert!(!s.is_play_session());
    }

    #[test]
    fn mark_saved_clears_dirty() {
        let mut s = EditSession::new(base());
        s.apply("p a at(1,0,0)").unwrap();
        assert!(s.is_dirty());
        s.mark_saved();
        assert!(!s.is_dirty());
    }

    #[test]
    fn selection_cleared_when_entity_missing() {
        let w = base();
        assert_eq!(valid_selection(&w, Some("a")), Some("a".to_string()));
        assert_eq!(valid_selection(&w, Some("zz")), None);
        assert_eq!(valid_selection(&w, None), None);
    }

    #[test]
    fn reload_decision() {
        assert_eq!(reload_action(false, false), ReloadAction::Nothing);
        assert_eq!(reload_action(false, true), ReloadAction::Nothing);
        assert_eq!(reload_action(true, false), ReloadAction::Reload);
        assert_eq!(reload_action(true, true), ReloadAction::AskUser);
    }
}
