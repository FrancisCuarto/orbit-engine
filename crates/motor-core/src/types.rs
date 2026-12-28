use std::collections::BTreeSet;

use glam::{EulerRot, Mat3, Vec2, Vec3};
use serde::{Deserialize, Serialize};

use crate::ui::{UiItem, UiKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum SceneMode {
    D2,
    #[default]
    D3,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SceneConfig {
    pub name: String,
    pub mode: SceneMode,
    pub bg: [f32; 4],
    /// Music that repeats while the scene plays.
    #[serde(default)]
    pub music: Option<Sound>,
}

/// Sounds an entity makes by itself (`sfx(...)`). At least one of the three is set.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sfx {
    pub jump: Option<String>,
    pub land: Option<String>,
    pub hurt: Option<String>,
    /// How loud all of them play, 0 to 1.
    pub vol: f32,
}

/// A sound file of `assets/` and how loud it plays (`vol`, 0 to 1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sound {
    pub file: String,
    pub vol: f32,
}

impl Default for SceneConfig {
    fn default() -> Self {
        Self {
            name: "untitled".to_string(),
            mode: SceneMode::D3,
            bg: [0.0706, 0.0706, 0.0941, 1.0], // #121218
            music: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Shape {
    Box { size: Vec3 },
    Sphere { radius: f32 },
    Rect { size: Vec2 },
    Circle { radius: f32 },
}

impl Shape {
    /// Returns axis-aligned half-extents in 3D space.
    pub fn local_half_extents(&self) -> Vec3 {
        match *self {
            Shape::Box { size } => size * 0.5,
            Shape::Sphere { radius } => Vec3::splat(radius),
            Shape::Rect { size } => Vec3::new(size.x * 0.5, size.y * 0.5, 0.25),
            Shape::Circle { radius } => Vec3::new(radius, radius, 0.25),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub pos: Vec3,
    pub rot: Vec3,
    pub scale: Vec3,
}

impl Default for Transform {
    fn default() -> Self {
        Self {
            pos: Vec3::ZERO,
            rot: Vec3::ZERO,
            scale: Vec3::ONE,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
pub struct PhysicsBody {
    pub is_static: bool,
    pub is_dynamic: bool,
    pub has_collider: bool,
    pub velocity: Vec3,
    pub grounded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Patrol {
    pub start: Vec3,
    pub end: Vec3,
    pub speed: f32,
    pub progress: f32,
    pub forward: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct BasicController {
    pub speed: f32,
    pub jump_speed: f32,
}

impl Default for BasicController {
    fn default() -> Self {
        Self {
            speed: 5.0,
            jump_speed: 7.0,
        }
    }
}

/// Health of an entity (`+hp(<max>)`). Only `max` is written in the DSL; `current` and
/// `invuln` (ticks left without taking damage) belong to the running game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Health {
    pub max: u32,
    pub current: u32,
    pub invuln: u32,
}

impl Health {
    /// Full health, not invulnerable.
    pub fn full(max: u32) -> Self {
        Self {
            max,
            current: max,
            invuln: 0,
        }
    }
}

/// A scene variable (`var <name>=<initial> [max=<n>]`). `value` is the running game's value;
/// it starts at `initial` and is not written in the DSL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Var {
    pub name: String,
    pub initial: f32,
    pub max: Option<f32>,
    #[serde(default)]
    pub value: f32,
}

impl Var {
    pub fn new(name: impl Into<String>, initial: f32, max: Option<f32>) -> Self {
        Self {
            name: name.into(),
            initial,
            max,
            value: initial,
        }
    }
}

/// A PNG image from the scene's `assets/` folder, optionally a horizontal sprite-sheet strip.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Sprite {
    /// Path relative to `assets/` (validated by [`crate::assets::validate_asset_path`]).
    pub file: String,
    /// Number of equal-width frames in the strip (>= 1).
    pub frames: u32,
    /// Animation speed in frames per second (> 0).
    pub fps: f32,
    /// Repeat the image (one frame) instead of stretching it: each copy is this many world
    /// units wide, keeping the frame's proportions (`tile` = 1, `tile=4`). 0 = not tiled.
    #[serde(default)]
    pub tile: f32,
    /// 2D scroll factor in `0..=2` (`parallax=F`): 1 moves with the world, 0 stays with the
    /// camera, in between is a far background, above 1 a near foreground. Only the look.
    #[serde(default = "default_parallax")]
    pub parallax: f32,
}

fn default_parallax() -> f32 {
    1.0
}

impl Sprite {
    pub const DEFAULT_FPS: f32 = 8.0;

    /// A single-frame image.
    pub fn still(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            frames: 1,
            fps: Self::DEFAULT_FPS,
            tile: 0.0,
            parallax: 1.0,
        }
    }
}

/// How a 3D model is sized to its entity's shape (`mdl(... fit=...)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ModelFit {
    /// Uniform scale so the model's bounding box fits inside the shape (the default).
    #[default]
    Contain,
    /// Per-axis scale so the model's bounding box fills the shape.
    Stretch,
    /// The model at its own size, its origin at the entity position.
    None,
}

/// A `.glb` model from the scene's `assets/` folder, drawn over the entity's shape
/// (`mdl(...)`). Only the look: physics always uses the shape.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelRef {
    /// Path relative to `assets/` (validated by [`crate::assets::validate_model_path`]).
    pub file: String,
    pub fit: ModelFit,
}

impl ModelRef {
    pub fn new(file: impl Into<String>) -> Self {
        Self {
            file: file.into(),
            fit: ModelFit::Contain,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Entity {
    pub id: String,
    pub transform: Transform,
    /// Position the entity returns to on `respawn` (set from `at(...)` in the DSL/patches).
    #[serde(default)]
    pub spawn: Vec3,
    pub shape: Shape,
    pub color: [f32; 4],
    pub physics: PhysicsBody,
    pub patrol: Option<Patrol>,
    pub controller: Option<BasicController>,
    pub tags: Vec<String>,
    /// Image drawn instead of the flat-colored shape (`img(...)`).
    #[serde(default)]
    pub sprite: Option<Sprite>,
    /// 3D model drawn over the shape (`mdl(...)`).
    #[serde(default)]
    pub model: Option<ModelRef>,
    /// Sounds it makes by itself (`sfx(...)`).
    #[serde(default)]
    pub sfx: Option<Sfx>,
    /// Element this entity is a copy of (`e <id> :<name>`).
    #[serde(default)]
    pub element: Option<String>,
    /// Health (`+hp(n)`).
    #[serde(default)]
    pub hp: Option<Health>,
    /// Runtime: the sprite is mirrored because the entity last moved left. Not in the DSL.
    #[serde(default)]
    pub facing_left: bool,
}

impl Entity {
    /// Creates an entity with default color/physics at `pos` (also used as its spawn point).
    pub fn new(id: impl Into<String>, shape: Shape, pos: Vec3) -> Self {
        Self {
            id: id.into(),
            transform: Transform {
                pos,
                ..Transform::default()
            },
            spawn: pos,
            shape,
            color: [0.8, 0.8, 0.8, 1.0],
            physics: PhysicsBody::default(),
            patrol: None,
            controller: None,
            tags: Vec::new(),
            sprite: None,
            model: None,
            sfx: None,
            element: None,
            hp: None,
            facing_left: false,
        }
    }

    pub fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().any(|t| t == tag)
    }

    /// World-space AABB. Rotation (`rot`, degrees) is honored by enclosing the rotated
    /// shape in an axis-aligned box; spheres/circles are rotation-invariant.
    pub fn aabb(&self) -> (Vec3, Vec3) {
        let local = self.shape.local_half_extents() * self.transform.scale;
        let r = self.transform.rot;
        let he = if r.length_squared() > 1e-12
            && matches!(self.shape, Shape::Box { .. } | Shape::Rect { .. })
        {
            let m = Mat3::from_euler(
                EulerRot::XYZ,
                r.x.to_radians(),
                r.y.to_radians(),
                r.z.to_radians(),
            );
            let abs = Mat3::from_cols(m.x_axis.abs(), m.y_axis.abs(), m.z_axis.abs());
            abs * local
        } else {
            local
        };
        (self.transform.pos - he, self.transform.pos + he)
    }
}

/// A reusable game element (`def <name> ...`): the look and behavior its copies start from.
/// Position, rotation and patrol always belong to each copy.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ElementDef {
    pub name: String,
    pub shape: Shape,
    pub color: [f32; 4],
    pub sprite: Option<Sprite>,
    #[serde(default)]
    pub model: Option<ModelRef>,
    /// Sounds it makes by itself (`sfx(...)`).
    #[serde(default)]
    pub sfx: Option<Sfx>,
    pub is_static: bool,
    pub is_dynamic: bool,
    pub has_collider: bool,
    pub controller: bool,
    /// Maximum health of each copy (`+hp(n)`).
    #[serde(default)]
    pub hp: Option<u32>,
    pub tags: Vec<String>,
    /// Comes from the scene's shared elements file (`use <file>.dsl`), not from a `def` line
    /// of the scene itself.
    #[serde(default)]
    pub shared: bool,
}

/// The shared elements file of a scene (`use <file>.dsl`).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Library {
    /// File name next to the scene, e.g. `elementos.dsl`.
    pub file: String,
    /// Shared elements deleted since the scene was opened, so saving drops them from the file.
    #[serde(default)]
    pub removed: Vec<String>,
    /// The scene was not read with a `use` line, it started sharing after: saving settles the file.
    #[serde(default)]
    pub new: bool,
}

/// `new` is not part of the scene: it reads back the same without it.
impl PartialEq for Library {
    fn eq(&self, other: &Self) -> bool {
        self.file == other.file && self.removed == other.removed
    }
}

impl Eq for Library {}

/// An `input <action>=<key>,<key>…` line: the keys, mouse and gamepad buttons of an action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InputBinding {
    pub action: String,
    pub keys: Vec<String>,
}

/// A `cam` line: one of the game's cameras. The first one is active when the scene starts.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cam {
    pub id: String,
    pub aim: CamAim,
    /// Vertical field of view in degrees (3D).
    pub fov: f32,
    /// 2D zoom: 1 shows 10 units of height.
    pub zoom: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CamAim {
    Follow(CamFollow),
    Fixed { at: Vec3, look: CamLook },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CamFollow {
    pub target: String,
    pub dist: f32,
    pub height: f32,
    pub yaw: i32,
    pub pitch: i32,
    pub smooth: f32,
    pub bounds: Option<(Vec2, Vec2)>,
    pub deadzone: Vec2,
    /// The player turns it (`InputState::look`).
    #[serde(default)]
    pub orbit: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum CamLook {
    Point(Vec3),
    Entity(String),
}

impl CamFollow {
    pub const DEFAULT_DIST: f32 = 8.0;
    pub const DEFAULT_HEIGHT: f32 = 1.0;
    pub const DEFAULT_YAW: i32 = 0;
    pub const DEFAULT_PITCH: i32 = -20;
    pub const DEFAULT_SMOOTH: f32 = 0.15;

    pub fn new(target: &str) -> Self {
        Self {
            target: target.to_string(),
            dist: Self::DEFAULT_DIST,
            height: Self::DEFAULT_HEIGHT,
            yaw: Self::DEFAULT_YAW,
            pitch: Self::DEFAULT_PITCH,
            smooth: Self::DEFAULT_SMOOTH,
            bounds: None,
            deadzone: Vec2::ZERO,
            orbit: false,
        }
    }

    /// Its `yaw` once the player has turned it `look` degrees.
    pub fn turned(&self, look: i32) -> i32 {
        if self.orbit {
            self.yaw + look
        } else {
            self.yaw
        }
    }
}

impl Cam {
    pub const DEFAULT_FOV: f32 = 45.0;
    pub const DEFAULT_ZOOM: f32 = 1.0;

    pub fn follow(id: &str, target: &str) -> Self {
        Self {
            id: id.to_string(),
            aim: CamAim::Follow(CamFollow::new(target)),
            fov: Self::DEFAULT_FOV,
            zoom: Self::DEFAULT_ZOOM,
        }
    }

    pub fn fixed(id: &str, at: Vec3, look: CamLook) -> Self {
        Self {
            id: id.to_string(),
            aim: CamAim::Fixed { at, look },
            fov: Self::DEFAULT_FOV,
            zoom: Self::DEFAULT_ZOOM,
        }
    }
}

/// Player input sampled once per tick: the input actions held down (`left`, `jump`, `dash`…).
/// Not part of the DSL; set by Studio or `simulate`. Ordered, so runs replay the same.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct InputState {
    #[serde(default)]
    pub held: BTreeSet<String>,
    /// Degrees (0 to 359) the player has turned an `orbit` camera, added to its `yaw`.
    #[serde(default)]
    pub look: i32,
}

impl InputState {
    /// Marks `action` as held this tick.
    pub fn press(&mut self, action: &str) {
        self.held.insert(action.to_string());
    }

    pub fn is_held(&self, action: &str) -> bool {
        self.held.contains(action)
    }

    pub fn is_idle(&self) -> bool {
        self.held.is_empty()
    }
}

/// Which entities a rule event matches: an id, `:element` copies or `+tag` holders.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Selector {
    Id(String),
    Element(String),
    Tag(String),
}

/// Comparison in `var(<name><op><n>)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CmpOp {
    Lt,
    Le,
    Gt,
    Ge,
    Eq,
    Ne,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VarCond {
    pub var: String,
    pub op: CmpOp,
    pub value: f32,
}

/// Gameplay triggers usable in `on <event> -> <actions>` rules.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RuleEvent {
    Goal,
    Hazard,
    Oob,
    Start,
    Touch(Selector, Selector),
    Interact(Selector, Selector),
    Var(VarCond),
    /// Once, after this many seconds.
    Timer(f32),
    /// Every this many seconds.
    Every(f32),
    Dead(Selector),
    /// The tick an input action goes from released to held.
    Press(String),
}

/// The entity an action works on: the event's `self`, its `other`, or a fixed id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum Target {
    This,
    Other,
    Id(String),
}

/// Actions a rule can take when its event fires.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum RuleAction {
    Win,
    Lose,
    /// `respawn` (the event's actor) or `respawn(<target>)`.
    Respawn(Option<Target>),
    Set(String, f32),
    Add(String, f32),
    Destroy(Target),
    Spawn {
        element: String,
        at: Option<Vec3>,
    },
    /// `p(<target> <patch tokens>)`: an entity patch applied in the running game.
    Patch {
        target: Target,
        tokens: Vec<String>,
    },
    Hurt(Target, u32),
    Heal(Target, u32),
    /// `goto(<scene>[ at=<id>])`: after this tick, the game moves to another scene.
    Goto {
        scene: String,
        at: Option<String>,
    },
    /// `save` (slot `"1"`) or `save(<slot>)`: after this tick, save the game to `<slot>`.
    Save(String),
    /// `load` (slot `"1"`) or `load(<slot>)`: after this tick, load the game from `<slot>`.
    Load(String),
    /// `camera(<id>[ <seconds>])`: switch the active camera (`seconds == 0` is a cut).
    Camera {
        id: String,
        seconds: f32,
    },
    /// `shake(<seconds>)`: shake the camera for `<seconds>` seconds.
    Shake(f32),
    /// `sound(<file> [vol=V])`: plays a sound once.
    Sound(Sound),
    /// `restart`: the game starts again.
    Restart,
    /// `quit`: the game closes.
    Quit,
}

/// `on <event> -> <action>, <action>…`. At most one rule per event.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Rule {
    pub event: RuleEvent,
    pub actions: Vec<RuleAction>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GameStatus {
    #[default]
    Playing,
    Won,
    Lost,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum SimEvent {
    Overlap {
        a: String,
        b: String,
    },
    GoalReached {
        entity: String,
        goal: String,
    },
    HazardHit {
        entity: String,
        hazard: String,
    },
    OutOfBounds {
        entity: String,
    },
    Respawned {
        entity: String,
    },
    GameOver {
        status: GameStatus,
    },
    /// `a` started touching `b` (ids in entity order).
    Touch {
        a: String,
        b: String,
    },
    /// `a` interacted with `b`.
    Interact {
        a: String,
        b: String,
    },
    VarChanged {
        name: String,
        value: f32,
    },
    Destroyed {
        entity: String,
    },
    Spawned {
        entity: String,
    },
    Hurt {
        entity: String,
        hp: u32,
        max: u32,
    },
    Dead {
        entity: String,
    },
    /// The game moved to another scene (`goto`).
    SceneChanged {
        scene: String,
    },
    /// The game was saved to `slot` (`save` or project `autosave`).
    GameSaved {
        slot: String,
    },
    /// The game was loaded from `slot` into `scene` (`load`).
    GameLoaded {
        slot: String,
        scene: String,
        skipped: u32,
    },
    /// The active camera changed (`camera(<id>[ <seconds>])`).
    CameraChanged {
        camera: String,
        seconds: f32,
    },
    /// The camera was shaken (`shake(<seconds>)`).
    Shake {
        seconds: f32,
    },
    /// A sound to play now. Whoever shows the game plays it; the simulation never waits for it.
    Sound {
        file: String,
        vol: f32,
    },
    /// A rule action could not run (the rule is named by its event or action).
    ActionFailed {
        rule: String,
        msg: String,
    },
    /// The game starts again: whoever runs it puts back the world it started with.
    Restarted,
    /// The game asks to be closed.
    Quit,
    /// A button of the interface was pressed. `run_button` emits it before anything else.
    Clicked {
        button: String,
    },
}

/// Bookkeeping of the running game's rules. Not part of the DSL.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct LogicState {
    /// Pairs of ids touching at the end of the last tick, each `(smaller, larger)`, sorted.
    pub touching: Vec<(String, String)>,
    /// Last value of each `var(...)` condition, keyed by its event text.
    pub conds: Vec<(String, bool)>,
    /// The input actions held on the last tick, to notice new presses.
    #[serde(default)]
    pub prev_held: BTreeSet<String>,
    /// Entities that ran out of health too late in a tick for `dead` rules; handled next tick.
    pub pending_dead: Vec<String>,
    /// Scene change asked for by a `goto` action this tick (the last one wins).
    #[serde(default)]
    pub goto: Option<GotoRequest>,
    /// Kept variables (`keep`) the current scene does not declare, waiting for one that does.
    #[serde(default)]
    pub carried: Vec<(String, f32)>,
    /// The player's kept health, when the current scene's player has no `+hp`.
    #[serde(default)]
    pub carried_hp: Option<u32>,
    /// Current scene name (file stem, without `.dsl`), set by the runner or client.
    #[serde(default)]
    pub scene: Option<String>,
    /// Save slot requested by a `save` action this tick (the last one wins).
    #[serde(default)]
    pub save: Option<String>,
    /// Save slot requested by a `load` action this tick (the last one wins).
    #[serde(default)]
    pub load: Option<String>,
    /// Active camera id (`None` = the scene's first camera).
    #[serde(default)]
    pub camera: Option<String>,
}

/// A pending `goto(<scene>[ at=<id>])`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GotoRequest {
    pub scene: String,
    pub at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct World {
    pub config: SceneConfig,
    /// Scene variables (`var` lines), in declaration order.
    #[serde(default)]
    pub vars: Vec<Var>,
    /// Reusable elements (`def` lines), in definition order.
    #[serde(default)]
    pub elements: Vec<ElementDef>,
    /// The shared elements file (`use` line), if the scene has one.
    #[serde(default)]
    pub library: Option<Library>,
    /// `input` lines (action bindings), in file order. Built-in actions not listed keep
    /// their default keys.
    #[serde(default)]
    pub inputs: Vec<InputBinding>,
    /// `cam` lines (the game's cameras), in declaration order. The first is active at start.
    #[serde(default)]
    pub cams: Vec<Cam>,
    /// `ui` lines (on-screen texts, bars and buttons), in file order.
    #[serde(default)]
    pub ui: Vec<UiItem>,
    pub entities: Vec<Entity>,
    pub tick: u64,
    pub events: Vec<SimEvent>,
    /// `on <event> -> <actions>` rules (at most one per event), in file order.
    #[serde(default)]
    pub rules: Vec<Rule>,
    #[serde(default)]
    pub status: GameStatus,
    /// Input applied on the next `step`.
    #[serde(default)]
    pub input: InputState,
    #[serde(default)]
    pub logic: LogicState,
}

impl World {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_entity(&self, id: &str) -> Option<&Entity> {
        self.entities.iter().find(|e| e.id == id)
    }

    /// Inserts the rule for `rule.event`, or replaces it in place (keeping its position, so
    /// the evaluation order does not change).
    pub fn set_rule(&mut self, rule: Rule) {
        match self.rules.iter_mut().find(|r| r.event == rule.event) {
            Some(slot) => *slot = rule,
            None => self.rules.push(rule),
        }
    }

    pub fn rule_for(&self, event: &RuleEvent) -> Option<&Rule> {
        self.rules.iter().find(|r| r.event == *event)
    }

    pub fn var(&self, name: &str) -> Option<&Var> {
        self.vars.iter().find(|v| v.name == name)
    }

    pub fn cam(&self, id: &str) -> Option<&Cam> {
        self.cams.iter().find(|c| c.id == id)
    }

    pub fn ui(&self, id: &str) -> Option<&UiItem> {
        self.ui.iter().find(|u| u.id == id)
    }

    /// Every action of the scene: those of its rules, then those of its buttons.
    pub fn actions(&self) -> impl Iterator<Item = &RuleAction> {
        self.rules
            .iter()
            .flat_map(|r| &r.actions)
            .chain(self.ui.iter().flat_map(|item| match &item.kind {
                UiKind::Button { actions, .. } => actions.as_slice(),
                _ => &[],
            }))
    }

    pub fn element(&self, name: &str) -> Option<&ElementDef> {
        self.elements.iter().find(|d| d.name == name)
    }

    /// How many entities are copies of element `name`.
    pub fn element_use_count(&self, name: &str) -> usize {
        self.entities
            .iter()
            .filter(|e| e.element.as_deref() == Some(name))
            .count()
    }

    pub fn get_entity_mut(&mut self, id: &str) -> Option<&mut Entity> {
        self.entities.iter_mut().find(|e| e.id == id)
    }
}
