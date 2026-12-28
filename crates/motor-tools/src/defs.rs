//! Tool definitions (name, description, input schema) for the MCP server and the assistant.

use serde_json::{json, Value};

/// Which client the tools are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolSet {
    /// The stdio MCP server: works on files, so it can load, save and write captures.
    Mcp,
    /// The Studio assistant: only the open game. `images` adds `capture_frame`.
    Assistant { images: bool },
}

/// One tool as offered to a model.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolDef {
    pub name: &'static str,
    pub description: &'static str,
    pub input_schema: Value,
}

impl ToolDef {
    /// The MCP `tools/list` entry (`inputSchema` key).
    pub fn to_mcp_json(&self) -> Value {
        json!({
            "name": self.name,
            "description": self.description,
            "inputSchema": self.input_schema,
        })
    }
}
const LOAD_SCENE_DESC: &str = "Load a .dsl scene file into the active World.";
const SAVE_SCENE_DESC: &str = "Serialize the active World to a .dsl file.";
const GET_DSL_SLICE_DESC: &str =
    "Return DSL lines for the active World, optionally filtered by substring.";
const APPLY_PATCH_DESC: &str = "Apply DSL patch lines atomically (all or nothing). One command per line:\n`e <id> @box(w,h,d)|@sphere(r)|@rect(w,h)|@circle(r) at(x,y[,z]) [rot(x,y,z)] [col(#rrggbb)] [img(file.png [frames=N] [fps=F] [tile[=W]] [parallax=P])] [mdl(file.glb [fit=stretch|none])] [sfx(jump=file land=file hurt=file [vol=0..1])] [+static +dyn +col +ctrl_basic +patrol(x,y,z..x,y,z v=2) +goal +hazard +<tag>]` add entity\n`def <name> @shape(..) [col(..)] [img(..)] [mdl(..)] [sfx(..)] [+static +dyn +col +ctrl_basic +<tag>]` create/replace a reusable element (copies keep their own overrides)\n`e <id> :<name> at(x,y[,z]) [overrides: @shape col img -img mdl -mdl sfx -sfx +comp -comp +tag -tag]` add a copy of an element\n`p <id> [at(..)] [rot(..)] [col(..)] [@shape(..)] [img(..)|-img] [mdl(..)|-mdl] [sfx(..)|-sfx] [v=<speed>] [+comp] [-comp]` patch entity; `p <id> :<name>` links it to an element and resets it to the element\n`d <id>` delete entity; `d :<name>` delete element (its copies stay as plain entities); `share <name>` element used by every scene of the game\n`scene <name> [mode=2d|3d] [bg=#rrggbb] [music=<file>|none [vol=0..1]]`\n`input <action>=<key>,<key>…` set an action's keys (built-ins left right fwd back jump attack interact pause keep defaults unless set; other names add actions); `input <action>=` removes it / resets a built-in. Keys: A-Z 0-9 F1-F12 Space Enter Escape Tab Backspace Shift Ctrl Alt Up Down Left Right, Mouse{Left,Right,Middle}, Pad{A,B,X,Y,LB,RB,LT,RT,Start,Select,Up,Down,Left,Right}, Stick{Left,Right,Up,Down}\n`cam <id> follow=<id> [dist=8 height=1 yaw=0 pitch=-20 smooth=0.15 bounds(x1,y1..x2,y2) deadzone(w,h) orbit]|at(x,y[,z]) [look=<id>|look(x,y,z)] [fov=45 zoom=1]` / `cam <id> none` camera (1st active; dist/yaw/pitch/look/fov/orbit 3D; bounds/deadzone/zoom 2D; orbit = the mouse turns it; fwd = where the camera looks). Without cam, 2D follows the player and 3D is a still view: a 3D game needs one\n`var <name>=<n> [max=<n>]` / `var <name> none` scene variable; `+hp(n)` health (a +hazard hit takes 1)\n`on <event> -> <action>[, <action>…]` rule (one per event; `-> none` removes). Events: start, touch(A B) (starts touching), interact(A B) (interact action within 1), press(action) (action pressed; self = player), var(<v><op><n>) (op < <= > >= == !=; when it becomes true), timer(s), every(s), dead(A), goal, hazard, oob. A/B = id, :element or +tag. Actions: win, lose, respawn[(x)], set(v n), add(v n), destroy(x), spawn(:elem [at(x,y[,z])]), p(x <p tokens>), hurt(x [n]), heal(x [n]), goto(scene [at=id]) (next scene of the game), save[(slot)], load[(slot)] (saved game; slot default 1), camera(cam [s]) (s-second transition), shake(s), sound(file [vol=0..1]), restart (from the first scene, nothing kept), quit; x = self|other|id\n`ui <id> text(Coins: {coins}/{coins.max})|bar(<var with max>|hp)|button(<label>) [top-left|top|top-right|left|center|right|bottom-left|bottom|bottom-right] [at(x,y)] [size=N] [w=N] [col(#rrggbb)] [screen=pause|won|lost] [-> <action>[, …]]` / `ui <id> none` on-screen text, bars and buttons, in px of a 720-high view; without at they stack. Not drawn yet\nImages are PNGs relative to the scene's assets/ folder (see list_assets); frames = horizontal sprite-sheet frames; tile repeats the image every W units (default 1) instead of stretching it; parallax (0..2, 2D) scrolls it slower (<1, far background; 0 stays with the camera) or faster (>1). mdl(...) draws a .glb 3D model over the shape (the shape stays the physical body), scaled to fit it. Sounds are .ogg or .wav in assets/; sfx = played by itself on jump, landing and losing health.\nExample: `p plat1 v=4 at(4,2,0)`";
const SIMULATE_DESC: &str = "Play-test a copy of the scene (the scene never changes, no reload needed): run N ticks with optional scripted input for +ctrl_basic entities; stops on win/lose. Reports events and where each player ended; save/load in the run use a fresh in-memory store. Use 'tries' to test several input scripts in one call (e.g. jump timings).";
const PROBE_SPATIAL_DESC: &str = "Inspect spatial overlaps, out-of-bounds entities, and positions.";
const GET_ENTITY_DESC: &str =
    "Compact state of one entity: shape, pos, vel, grounded, patrol, tags, element, img, mdl, sfx.";
const GET_FEEDBACK_DESC: &str = "Read human feedback from Orbit Engine Studio: viewport pins (PIN <entity> (pos): note) and Intent Board cards (CARD/LINK lines). Looks next to the last loaded/saved scene unless 'dir' is given.";
const LIST_ASSETS_DESC: &str = "List the PNG images (pixel size), .glb models (meshes, size) and .ogg/.wav sounds (seconds) in the scene's assets/ folder, to pick img(...), mdl(...) and sound files.";
const CAPTURE_FRAME_DESC: &str = "Render the active World offscreen and return it as a PNG image. Prefer probe_spatial when text is enough (far fewer tokens).";

const ASSISTANT_FEEDBACK_DESC: &str = "Read the person's notes from Orbit Engine Studio, saved next to the open scene: viewport pins (PIN <entity> (pos): note) and Intent Board cards (CARD/LINK lines). Reading never deletes them.";
const ASSISTANT_ASSETS_DESC: &str = "List the PNG images (pixel size), .glb models (meshes, size) and .ogg/.wav sounds (seconds) in the open scene's assets/ folder, to pick img(...), mdl(...) and sound files.";
const MAKE_MODEL_DESC: &str = "Make a 3D model with Sculta and save it as assets/<name>.glb; then show it with mdl(<name>.glb). Use it when the scene needs a 3D object and no .glb in list_assets fits. Call it first with only `name` to get the Sculta-Pipe language reference, then with `code` (Z-up, meters; each named part is a piece, e.g. `casco = box(2,1,0.5) | mat(\"madera\", color=(0.5,0.3,0.1))`). Returns a short report with the saved size; set `preview` only if you must see it (an image costs many tokens). Never overwrites models the person added.";
const ASSISTANT_CAPTURE_DESC: &str = "See the scene as the person sees it in Studio, as a PNG image. Prefer probe_spatial or get_dsl_slice when text is enough (far fewer tokens).";

fn def(name: &'static str, description: &'static str, input_schema: Value) -> ToolDef {
    ToolDef {
        name,
        description,
        input_schema,
    }
}

fn no_params() -> Value {
    json!({ "type": "object", "properties": {} })
}

fn load_scene_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "description": "Path to .dsl file"
            }
        },
        "required": [
            "path"
        ]
    })
}

fn save_scene_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "path": {
                "type": "string",
                "description": "Output .dsl path"
            }
        },
        "required": [
            "path"
        ]
    })
}

fn get_dsl_slice_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "filter": {
                "type": "string",
                "description": "Optional entity/tag filter"
            }
        }
    })
}

fn apply_patch_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "patch_str": {
                "type": "string",
                "description": "Newline-separated patch commands"
            }
        },
        "required": [
            "patch_str"
        ]
    })
}

fn simulate_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "ticks": {
                "type": "integer",
                "minimum": 0
            },
            "dt": {
                "type": "number",
                "description": "Timestep in seconds (default 1/60)"
            },
            "inputs": {
                "type": "string",
                "description": "Comma-separated '<from>-<to>:<keys>' or '<tick>:<keys>' (ticks from the start, inclusive); keys = input actions joined by '+': left|right|fwd|back|jump|attack|interact|pause or the scene's own `input` actions (act = interact), look(<degrees>) = how far the player has turned an `orbit` camera, or click(<button id>) (single tick only, presses an interface button before that tick). E.g. '0-90:right,40-42:right+jump,100:click(jugar)'"
            },
            "tries": {
                "type": "array",
                "items": { "type": "string" },
                "maxItems": 20,
                "description": "Instead of 'inputs': several input scripts, each run from the same start; one result line per try"
            }
        },
        "required": [
            "ticks"
        ]
    })
}

fn probe_spatial_schema() -> Value {
    json!({
        "type": "object",
        "properties": {}
    })
}

fn get_entity_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "id": {
                "type": "string",
                "description": "Entity id"
            }
        },
        "required": [
            "id"
        ]
    })
}

fn get_feedback_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "dir": {
                "type": "string",
                "description": "Directory containing pin_feedback.json / intent.ir.txt"
            },
            "clear": {
                "type": "boolean",
                "description": "Delete the feedback files after reading (mark as handled)"
            }
        }
    })
}

fn list_assets_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "dir": {
                "type": "string",
                "description": "Optional folder to list instead of the scene's assets/"
            }
        }
    })
}

fn make_model_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "name": {
                "type": "string",
                "description": "File name without extension: lowercase letters, digits, _ or - (e.g. casa)"
            },
            "code": {
                "type": "string",
                "description": "Sculta-Pipe code; omit it to get the language reference"
            },
            "preview": {
                "type": "boolean",
                "description": "Also return a picture of the model (default false; costs many tokens)"
            }
        },
        "required": ["name"]
    })
}

fn capture_frame_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "width": {
                "type": "integer",
                "minimum": 1
            },
            "height": {
                "type": "integer",
                "minimum": 1
            },
            "camera": {
                "type": "string",
                "description": "Optional: id of a `cam` in the scene to render from"
            },
            "out_path": {
                "type": "string",
                "description": "Optional: also write the PNG to this path"
            }
        }
    })
}

fn assistant_capture_schema() -> Value {
    json!({
        "type": "object",
        "properties": {
            "camera": {
                "type": "string",
                "description": "Optional: id of a `cam` in the scene to render from"
            }
        }
    })
}

/// The tools for `set`, in a stable order.
pub fn tool_defs(set: ToolSet) -> Vec<ToolDef> {
    match set {
        ToolSet::Mcp => vec![
            def("load_scene", LOAD_SCENE_DESC, load_scene_schema()),
            def("save_scene", SAVE_SCENE_DESC, save_scene_schema()),
            def("get_dsl_slice", GET_DSL_SLICE_DESC, get_dsl_slice_schema()),
            def("apply_patch", APPLY_PATCH_DESC, apply_patch_schema()),
            def("simulate", SIMULATE_DESC, simulate_schema()),
            def("probe_spatial", PROBE_SPATIAL_DESC, probe_spatial_schema()),
            def("get_entity", GET_ENTITY_DESC, get_entity_schema()),
            def("get_feedback", GET_FEEDBACK_DESC, get_feedback_schema()),
            def("list_assets", LIST_ASSETS_DESC, list_assets_schema()),
            def("make_model", MAKE_MODEL_DESC, make_model_schema()),
            def("capture_frame", CAPTURE_FRAME_DESC, capture_frame_schema()),
        ],
        ToolSet::Assistant { images } => {
            let mut defs = vec![
                def("get_dsl_slice", GET_DSL_SLICE_DESC, get_dsl_slice_schema()),
                def("apply_patch", APPLY_PATCH_DESC, apply_patch_schema()),
                def("simulate", SIMULATE_DESC, simulate_schema()),
                def("probe_spatial", PROBE_SPATIAL_DESC, probe_spatial_schema()),
                def("get_entity", GET_ENTITY_DESC, get_entity_schema()),
                def("get_feedback", ASSISTANT_FEEDBACK_DESC, no_params()),
                def("list_assets", ASSISTANT_ASSETS_DESC, no_params()),
                def("make_model", MAKE_MODEL_DESC, make_model_schema()),
            ];
            if images {
                defs.push(def(
                    "capture_frame",
                    ASSISTANT_CAPTURE_DESC,
                    assistant_capture_schema(),
                ));
            }
            defs
        }
    }
}
