# Orbit Engine DSL v0.1 Specification

Orbit Engine's DSL is an ultra-compact, line-oriented declarative format designed for **minimum token consumption** by AI agents and instant human readability.

## 1. General Rules
- Lines starting with `#` or empty lines are ignored.
- Whitespace separates tokens; no JSON braces, quotes, or boilerplate are needed.
- Default values are omitted on serialization when they match defaults (e.g. `rot(0,0,0)`).
- Canonical line order: `scene`, `use`, `var`, `input`, `cam`, `ui`, `def`, `e`, `on`. Scenes that
  use no variables, inputs, cameras, interface, health or new rule forms serialize exactly as before.

## 2. Scene Header
```text
scene <name> [mode=2d|3d] [bg=#rrggbb] [music=<file> [vol=<0..1>]]
```
- `name`: Semantic scene identifier (default: `untitled`).
- `mode`: `2d` or `3d` (default: `3d`).
- `bg`: Hex background color (default: `#121218`).
- `music`: a sound file that repeats while the scene plays; `vol` is its volume (default `1`). See §3k.

## 3. Entity Declaration
```text
e <id> @<primitive>(<params>) at(<x>,<y>[,<z>]) [rot(<x>,<y>,<z>)] [col(#rrggbb)] [img(...)] [mdl(...)] [sfx(...)] [+components...]
```
A copy of an element (§3c) uses `e <id> :<element> at(...)` instead and may leave out the shape.

### Primitives (`@<primitive>(...)`)
- `@box(w,h,d)` — 3D axis-aligned box with full dimensions `(w, h, d)`.
- `@sphere(r)` — 3D sphere with radius `r`.
- `@rect(w,h)` — 2D rectangle with full dimensions `(w, h)`.
- `@circle(r)` — 2D circle with radius `r`.

### Spatial & Visual Attributes
- `at(x,y,z)` or `at(x,y)` — World position (2D defaults `z = 0`).
- `rot(x,y,z)` — Euler rotation in degrees, XYZ order (default `0,0,0`). Physics uses the
  axis-aligned box that encloses the rotated shape (no oriented collisions).
- `col(#rrggbb)` — Albedo hex color (default `#cccccc`). With an image it is only the fallback.
- `img(<file>.png [frames=N] [fps=F] [tile[=W]] [parallax=P])` — Draw a PNG instead of the flat color (see §3d).
- `mdl(<file>.glb [fit=contain|stretch|none])` — Draw a 3D model over the shape (see §3g).
- `sfx([jump=<file>] [land=<file>] [hurt=<file>] [vol=<0..1>])` — Sounds it makes by itself (see §3k).

### Components (`+...`)
- `+static` — Immovable static body.
- `+dyn` — Dynamic body affected by gravity and velocity.
- `+col` — Enables AABB collision detection and resolution.
- `+ctrl_basic` — Player controller (speed 5, jump 7). Reads per-tick input: left/right on X,
  fwd/back on Z (3D only; with a camera, as it sees them, §3j), jump when grounded. Studio maps WASD/arrows + Space; headless runs
  use scripted input (see §5).
- `+patrol(x1,y1,z1..x2,y2,z2 v=<speed>)` — Deterministic back-and-forth patrol between two points at `speed` units/sec.
- `+hp(<n>)` — Health, a whole number >= 1 (written after `+ctrl_basic`, before `+patrol`).
  Starts full. An actor with health overlapping a `+hazard` loses 1 and is invulnerable for
  1 s. At 0 it fires `dead(...)` (§3b). May go in a `def`; copies override with `+hp(n)` or
  `-hp`. Current health is part of the running game, not of the file.
- `+goal` / `+hazard` / `+<custom>` — Semantic gameplay tags. An actor (`+dyn` or
  `+ctrl_basic`) overlapping a `+goal` / `+hazard` emits `goal(...)` / `hazard(...)` events.

Dynamic bodies standing on a moving (`+patrol`) collider are carried along with it.

## 3b. Game Logic: Variables and Rules
```text
var <name>=<number> [max=<number>]
on <event> -> <action>[, <action>…]
```

**Variables** are numbers of the game (coins, keys, time). Names use letters (accents and
`ñ` too), digits and `_`, not starting with a digit. `max` caps `set`/`add`. The file holds
the starting value; the running game's value changes with rules and resets with the scene.

**Rules.** At most one rule per event (the event with its arguments is the key: a new rule for
the same event replaces the old one in place; `on <event> -> none` removes it). A rule runs
its actions in order. Every variable, element, camera and id a rule names must exist; deleting
one that a rule uses is an error naming the rule.

Selectors `A`/`B`: an id, `:element` (its copies) or `+tag`. Targets `x`: `self`, `other` or
an id.

| Event | Fires | `self` / `other` |
| --- | --- | --- |
| `start` | on the first tick | — |
| `touch(A B)` | when A and B **start** touching (boxes overlap or are ≤ 0.02 apart) | A / B |
| `interact(A B)` | when the `interact` action is pressed with A within 1 unit (box to box) of B | A / B |
| `press(action)` | the tick an input action goes from released to held (see §3i) | the player (first `+ctrl_basic` entity) / — |
| `var(<v><op><n>)`, op `< <= > >= == !=` | when the condition **becomes** true | — |
| `timer(s)` / `every(s)` | once at `s` seconds / every `s` seconds (`round(s×60)` ticks) | — |
| `dead(A)` | when A's health reaches 0 | A |
| `goal` / `hazard` | an actor (`+dyn` or `+ctrl_basic`) overlaps a `+goal` / `+hazard` | actor / tagged entity |
| `oob` | an actor falls below `y = -50` | actor |

| Action | Effect |
| --- | --- |
| `win`, `lose` | end the game (status won or lost); the simulation stops advancing |
| `respawn`, `respawn(x)` | back to its spawn point (`at(...)` of its declaration or last `p ... at(...)`); `self` by default |
| `set(v n)`, `add(v n)` | change a variable (respects `max`) |
| `destroy(x)` | remove the entity from the running game |
| `spawn(:elem [at(x,y[,z])])` | add a copy at `at`, or where `self` is; its id is `<elem>_<k>`, the smallest free `k` |
| `p(x <p tokens>)` | apply an entity patch (§4) in the running game, e.g. `p(puerta -col)` |
| `hurt(x [n])` | take `n` (default 1) health unless invulnerable; 1 s invulnerability |
| `heal(x [n])` | give `n` (default 1) health, up to the maximum |
| `goto(scene [at=id])` | after this tick, the game moves to another scene of its folder (§3e) |
| `save`, `save(<slot>)` | after this tick, save the game to `<slot>` (default `1`, written `save`; last one in a tick wins; §3h) |
| `load`, `load(<slot>)` | after this tick, load the game from `<slot>` (default `1`, written `load`; last one in a tick wins; §3h) |
| `camera(<id> [s])` | switch the active camera to `<id>` (`s` > 0 = transition in seconds; omitted = cut; no-op if already active; last one in a tick wins; §3j) |
| `shake(<s>)` | shake the camera for `s` seconds (`s` > 0; cosmetic, never changes physics; §3j) |
| `sound(<file> [vol=<0..1>])` | play a sound once (cosmetic, never changes the game; §3k) |
| `restart` | after this tick, put back the world the run started with (first scene, nothing kept; error in `on start`) |
| `quit` | close the game (exported game exits, Studio runs Reset, `simulate` stops) |

An action that cannot run in the game (e.g. the entity was destroyed) is skipped and reported
as `failed(<event>: <reason>)`; the game goes on.

**Evaluation order** (each tick, after physics; deterministic):
1. invulnerability counts down; `+hazard` hits hurt actors with health;
2. every rule except `var` and `dead`, in file order, each over its matches in entity order;
3. `dead` rules for what reached 0 health so far this tick;
4. `var` rules whose condition just became true.
Deaths caused in steps 3–4 fire `dead` on the next tick.

```text
var monedas=0 max=3
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on interact(:heroe cofre) -> spawn(:moneda at(8.5,1))
on var(monedas>=3) -> p(puerta -col)
on every(1) -> add(tiempo -1)
on dead(:heroe) -> lose
on goal -> win
```

## 3c. Elements (`def`) and Copies
An **element** is a reusable kind of thing in the game (the hero, a bat, a coin). Define it
once, then place as many **copies** as you want:
```text
def <name> @<primitive>(...) [col(#rrggbb)] [img(...)] [mdl(...)] [sfx(...)] [+components...] [+tags...]
e <id> :<name> at(<x>,<y>[,<z>]) [rot(...)] [overrides...] [+patrol(...)]
```
- `<name>`: any text without spaces or parentheses that does not start with `+ - @ # :`
  (e.g. `heroe`, `murcielago_rojo`).
- A `def` holds what every copy shares: shape, color, image, model, sounds, components and tags.
  Position, rotation and `+patrol` belong to each copy, so `at`, `rot`, `+patrol`, `-<x>` and
  `:<x>` are rejected inside a `def`.
- In a file, a `def` must come before the copies that use it, and each name is defined once.
  A copy of an unknown element is an error that names the line.
- **Overrides** on a copy are only the differences from its element: `@shape(...)`,
  `col(...)`, `img(...)` or `-img` (no image), `mdl(...)` or `-mdl` (no model),
  `sfx(...)` or `-sfx` (no sounds), `+comp`/`-comp`, `+tag`/`-tag`.

**Inheritance rules**
- A copy is "element + its overrides". The serializer writes only the overrides, in this order:
  shape, `col`, `img`/`-img`, `mdl`/`-mdl`, `sfx`/`-sfx`, components, removed tags, added tags.
- Replacing a `def` (sending `def` again for an existing name) updates every copy: each copy
  keeps its own overrides and takes everything else from the new definition.
- `p <id> :<name>` links an entity to an element and resets it to the element (position,
  rotation and patrol are kept).
- `d :<name>` deletes the element. Its copies stay in the scene as plain entities with the
  same look and behavior.

The scene file is written in this order: `scene`, `use` (§3f), `var`, `input` (§3i), `cam`
(§3j), `ui` (§3l), `def` lines, `e` lines, `on` rules.

## 3d. Images (`img`)
```text
img(<file>.png [frames=N] [fps=F] [tile[=W]] [parallax=P])
```
- `<file>` is a path relative to the scene's `assets/` folder (for `levels/one.dsl` that is
  `levels/assets/`). Subfolders are allowed (`img(enemies/bat.png)`).
- Paths must be relative: no leading `/`, no `..`, no `\`, no `:`, no spaces or parentheses,
  and must end in `.png` (any case).
- `frames=N` (default `1`) splits the image into N equal-width frames laid out left to right
  (a sprite sheet strip). `fps=F` (default `8`) is the animation speed; the clock runs at 60
  ticks per second.
- The image (one frame of it) fills the entity's shape: width × height for `@rect`/`@box`,
  a square of the diameter for `@circle`/`@sphere`. Give the shape the frame's proportions
  (a 16×16 frame → `@rect(1,1)`). It is drawn with nearest filtering (crisp pixel art),
  unlit, and flipped horizontally when the entity faces left (controller input or patrol
  direction). Pixels with alpha below 0.5 are transparent.
- `tile` repeats the frame instead of stretching it: each copy is `W` units wide (`tile` alone
  = 1) and keeps the frame's proportions, starting at the shape's top-left corner. A 32×16
  grass strip with `tile=2` covers `@rect(20,1)` with ten 2×1 copies; a 256×160 mountain range
  with `tile=16` is 16×10 units per copy. Written `tile` when `W` is 1.
- `parallax=P` (`0` to `2`, default `1`, 2D only) makes the image a scrolling layer: it is
  drawn moved by `(1 − P) ×` the camera position, so `P < 1` is a far background that scrolls
  slower, `0` stays fixed on screen (a sky) and `P > 1` is a near foreground. Only the look
  moves: physics, rules and picking use the entity's own position. Put layers behind with a
  negative `z` (`at(x,y,-8)`): in 2D a bigger `z` is drawn in front.
- **Walking animation.** A `+dyn +ctrl_basic` entity animates only while it walks. With 3 or
  more frames, frame 0 is standing still, the last frame is in the air and the frames in
  between are the walk cycle; with 2 frames it stands on frame 0. Everything else loops its
  whole strip.
- An entity with `+hp` blinks while it is invulnerable after a hit.
- If the file is missing or is not a valid PNG, the entity is drawn with its shape and color
  and the renderer reports the file as missing. Physics never depends on the image.

## 3e. Several Scenes: `goto` and `proyecto.orbit`
A game can be several `.dsl` files in one folder (levels, rooms, an end screen), sharing that
folder's `assets/`. Each scene still opens and plays on its own.

- **Scene names** are file names without `.dsl`: `goto(nivel2)` loads `nivel2.dsl` from the
  same folder. Letters, digits, `_` and `-` only (no folders); `goto(nivel2.dsl)` is accepted
  and written as `goto(nivel2)`.
- `goto(nivel2 at=puerta)` also places every `+ctrl_basic` entity of the new scene on the
  entity `puerta` of that scene (it becomes their respawn point too).
- The change happens **after the tick**; if several `goto` run in one tick, the last one wins.
  The new scene starts from its file (tick 0, so its `timer`s count from the entry). Going to
  the current scene restarts it. A game already won or lost does not change scene.
- If the scene does not exist, does not parse, or lacks the `at` entity, the game stays
  where it is and reports `failed(goto(nivel2): <reason>)`.

The optional **project file** `proyecto.orbit`, in the same folder, names the game, its first
scene, whether to autosave on scene changes, and what carries over from one scene to the next:
```text
# comments start with #
game La_isla_del_faro start=nivel1 autosave
keep monedas hp
```
- `game <name> start=<scene> [autosave]`: required, once. Use `_` instead of spaces in the
  name. Optional `autosave` saves the game to slot `auto` after every scene change (omitted on
  serialization when off).
- `keep <name>...`: variables whose value passes to the next scene (clamped to its `max`);
  `hp` is the health of the player (`+ctrl_basic` with `+hp`). A kept variable the next scene
  does not declare waits for the next scene that does. Without `keep`, every scene starts from
  its own values.

Agents: `load_scene` adds one line when the scene is part of a project, e.g.
`project La_isla_del_faro start=nivel1 keep=monedas,hp scenes=fin,nivel1,nivel2`, followed by
`; warn: ...` for scenes that do not exist, missing entry points or kept variables no scene
declares. `simulate` follows `goto` into the folder's scenes and lists `scene(<name>)`; a
scene that was never loaded from or saved to a file cannot follow it and says
`goto(...) not followed`. `motor-cli run proyecto.orbit` plays the game from its start scene.

## 3f. Shared Elements (`use`)
The elements of a game can live in one file that every scene uses, so a coin is defined once
for all levels:
```text
scene nivel1 mode=2d
use elementos.dsl
e moneda1 :moneda at(3,1)
```
`elementos.dsl`, next to the scene, has only `def` lines and `#` comments:
```text
def moneda @circle(0.3) col(#ffd54f)
```
- `use <file>.dsl`: at most once, before any `def` or `e` line. The file name has letters,
  digits, `_` or `-` and ends in `.dsl`; it is always in the scene's folder.
- Its elements work like the scene's own (copies, overrides, `:moneda` in rules). A scene
  `def` with the same name is an error (`element 'moneda' is already in elementos.dsl`).
- A missing file, or any other line in it, stops the scene from loading and the error names
  the file. Parsing scene text without a folder fails with `use needs the scene's folder`.
- Saving writes both files. The shared file keeps the elements other scenes put there; a
  shared element deleted with `d :<name>` is removed from it.
- The scene file is written as `scene`, `use`, `var`, `input`, `cam`, `ui`, `def`, `e`, `on`. The agents' view
  (`get_dsl_slice`) shows every element and names the shared ones on the `use` line:
  `use elementos.dsl moneda pinchos`. Those names are optional and checked when parsing.
- Patch `share <name>` moves an element to the shared file (when the scene has none
  yet, saving uses the folder's `elementos.dsl` or `elements.dsl`, or else creates one).
  `def <name> ...` on a shared element replaces it in the shared file.

## 3g. 3D Models (`mdl`)
```text
mdl(<file>.glb [fit=contain|stretch|none])
```
- `<file>` follows the same path rules as `img` (relative to `assets/`, no `..`, no spaces)
  and must end in `.glb` (binary glTF 2.0, any case). `.gltf` with separate files is not
  supported.
- The model is only the look. The shape (`@box`, `@sphere`, ...) stays the physical body:
  collisions, `+goal`/`+hazard` and probes use the shape, never the mesh.
- `fit` says how the model is scaled to the shape (default `contain`, which is not written):
  - `contain` — uniform scale so the model fits inside the shape, centered.
  - `stretch` — scale each axis to fill the shape exactly.
  - `none` — the model's own size in meters, centered on the entity.
- glTF is Y-up and in meters, like the engine. Node transforms, base colors and base color
  textures are drawn; skins, morph targets, animations and lights are ignored for now.
- When both are set, the model wins over `img` if it loads. If the file is missing or broken,
  the entity falls back to its image or color and the renderer reports the file as missing.
- Probes show ` mdl=<file>`.

## 3h. Saved Games
Saved games use a line-oriented text format in the same style as the scene DSL, storing only
what changed from the scene file so loading restores the exact running `World`:
```text
orbit-save 1
scene nivel1
tick 1834
var monedas=3
carry llaves=1
gone moneda_1 moneda_3
e moneda_4 :moneda at(2,1)
s heroe pos(4.2500005,1.4,0) vel(0,-0.16349998,0) ground=1 hp=2 inv=31 face=left
s plat1 pos(3.1,2,0) pat=0.53125,back
touch heroe suelo
cond 1 var(monedas>=5)
held interact
```

- **Slot names** are 1 to 32 ASCII letters, digits, `_` or `-` (no folders or spaces). Default
  slot is `1`; `auto` is used for autosaves.
- Blank lines and `#` comments are ignored. Default values (unchanged from the scene) are
  omitted; a fresh scene with no changes writes only `orbit-save 1` and `scene <name>`.
- State numbers (`var`, `carry`, `pos`, `spawn`, `vel`, `pat`) are written with exact `f32`
  precision (`fmt_exact`) so reloading replays identically. Pending per-tick requests (`goto`,
  `save`, `load`), `events`, and `input` are never written.

| Line | Meaning |
| --- | --- |
| `orbit-save <version>` | Required first line (current format version `1`). Higher versions fail with a clear message. |
| `scene <name>` | Required scene file stem (without `.dsl`). |
| `tick <n>` | Current simulation tick (omitted when `0`). |
| `status won\|lost` | Game status when not `playing`. |
| `var <name>=<value>` | Scene variable whose value differs from its initial value. |
| `carry <name>=<value>` | Kept variable carried from another scene that this scene does not declare. |
| `carry_hp <n>` | Kept player health when this scene's player has no `+hp`. |
| `cam <id>` | Active camera id when it is not the scene's first camera (skipped if missing). |
| `gone <id>...` | Base scene entities that were destroyed (single line). |
| `e <entity line>` | Newly spawned entity, or base entity whose DSL line changed (ignoring position/spawn), written with canonical `e` syntax. |
| `s <id> <fields...>` | Entity gameplay state that differs from the base entity (or its `e` line): `pos(x,y,z)`, `spawn(x,y,z)`, `vel(x,y,z)`, `ground=0\|1`, `hp=<n>`, `inv=<ticks>`, `face=left\|right`, `pat=<progress>,fwd\|back`. |
| `order <id>...` | Entity order, written only when the order after applying `gone` and `e` differs from the running world. |
| `touch <a> <b>` | Entity pair touching at the end of the last tick. |
| `cond 0\|1 <key>` | Last value of a `var(...)` rule condition. |
| `held <action>...` | Input actions held on the last tick (e.g. `held interact`; the old name `act` reads as `interact`). Actions the scene no longer has are skipped. |
| `pending <id>...` | Entities awaiting `dead(...)` rules on the next tick. |

When loading against a modified scene, entries that refer to entities, variables, cameras, or
elements no longer in the scene are skipped and counted (`skipped`). Any other malformed line
fails the load with the line number and leaves the world unchanged.

**Order after each tick** (fixed, handled between ticks by the runner):
1. **Save**, if requested this tick: saves the world in its current scene, without any pending
   `goto`, emitting `saved(<slot>)`.
2. **Load**, if requested this tick: on success, replaces the world, discards any pending
   `goto`, and emits `loaded(<slot> <scene>)` (or `loaded(<slot> <scene> skipped=<n>)` when
   `n > 0`). On failure (empty slot, broken file, missing scene), leaves the world unchanged,
   emits `failed(load...: <reason>)`, and continues to step 3.
3. **Scene change** (`goto`), only while the game status is `playing` (from a button, always: §3l).
4. **Autosave**: if step 3 changed the scene, `proyecto.orbit` enables `autosave`, and the
   new scene is **not a menu** (a scene with no player and at least one button on the game
   screen), saves the new scene (at tick 0) to slot `auto`, emitting `saved(auto)`. Entering
   a menu never overwrites `auto`, whether from a rule or a button; scenes without `ui`
   autosave as before.

Steps 1 and 2 still run when the game is `won` or `lost`. If `restart` ran this tick, step 1
still runs, steps 2–4 are skipped, and the runner puts back the world the run started with.
Each save or load failure reports
`failed(save...: <reason>)` or `failed(load...: <reason>)` without stopping the game.

## 3i. Input Actions (`input`)

Players press **actions**, and each action listens to some keys, mouse buttons and gamepad
buttons. Eight actions are built in, with these keys:

| Action | Keys | Used by |
| --- | --- | --- |
| `left` / `right` | `A,Left,PadLeft,StickLeft` / `D,Right,PadRight,StickRight` | `+ctrl_basic` (X) |
| `fwd` / `back` | `W,Up,PadUp,StickUp` / `S,Down,PadDown,StickDown` | `+ctrl_basic` (Z, 3D only) |
| `jump` | `Space,PadA` | `+ctrl_basic` |
| `attack` | `J,MouseLeft,PadX` | rules (`press(attack)`) |
| `interact` | `E,PadY` | `interact(A B)` |
| `pause` | `Escape,PadStart` | rules |

An `input` line replaces a built-in action's keys or adds an action of the scene's own:

```text
input jump=Space,PadA,W
input dash=Shift,PadB
on press(dash) -> p(self at(4,0))
```

- One line per action, written after the `var` lines. An action appears once; names follow
  the variable name rules.
- **Keys** (read case-insensitively, written as here): `A`–`Z`, `0`–`9`, `F1`–`F12`, `Space
  Enter Escape Tab Backspace Shift Ctrl Alt Up Down Left Right` (arrows), `MouseLeft
  MouseRight MouseMiddle`, gamepad `PadA PadB PadX PadY` (Xbox positions) `PadLB PadRB PadLT
  PadRT PadStart PadSelect PadUp PadDown PadLeft PadRight` (d-pad) and the left stick
  `StickLeft StickRight StickUp StickDown`. A stick direction counts as pressed past half its
  travel (deadzone 0.5, as in Godot 4). A key may serve several actions.
- Built-in actions without a line keep their keys and are not written.
- Patches: `input <action>=<keys>` creates or replaces (in place); `input <action>=` removes
  the scene's own action or resets a built-in one to its keys. Removing an action a rule
  uses fails.
- Input scripts (§5) and `press(...)` name actions, not keys, so changing the keys never
  changes a play-test.

## 3j. Cameras (`cam`)

Without `cam` lines, a 2D game follows the first `+ctrl_basic` entity inside the level, and a 3D
game is seen from a still view that the player can turn and zoom with the mouse (`shake` does nothing there).

```text
cam principal follow=jugador dist=9 pitch=-25
cam lateral follow=jugador bounds(-20,-5..40,15) deadzone(2,1)
cam faro at(10,6,-4) look=faro
```

Each `cam` line declares one of the game's cameras: `cam <id>` plus **one** of
`follow=<entity>` or `at(x,y[,z])`. The remaining options are optional, in any order, and
default values are omitted on serialization.

| Attribute | With | Mode | Default | Range | Meaning |
| --- | --- | --- | --- | --- | --- |
| `dist=` | `follow` | 3D | `8` | `0.5` to `500` | distance to what the camera looks at |
| `height=` | `follow` | 2D and 3D | `1` | `-100` to `100` | vertical offset above the entity's center |
| `yaw=` | `follow` | 3D | `0` | integer, `-360` to `360` | turn: `0` = camera on +Z looking toward −Z; `90` = camera on +X |
| `pitch=` | `follow` | 3D | `-20` | integer, `-89` to `89` | tilt: negative looks downward |
| `smooth=` | `follow` | 2D and 3D | `0.15` | `0` to `10` | seconds to catch up (`0` = locked) |
| `bounds(x1,y1..x2,y2)` | `follow` | 2D | level bounds | `x1 < x2`, `y1 < y2` | visible area limits on all four sides |
| `deadzone(w,h)` | `follow` | 2D | `0,0` | `>= 0` | box in which the target moves without moving the camera |
| `orbit` | `follow` | 3D | no | — | the player turns it by dragging with the right mouse button |
| `look=<entity>` or `look(x,y,z)` | `at` | 3D | `0,0,0` | — | what the camera looks at |
| `fov=` | both | 3D | `45` | `10` to `120` | vertical field of view in degrees |
| `zoom=` | both | 2D | `1` | `0.05` to `100` | `1` = 10 world units tall; `2` = twice as close |

- **Canonical order** inside the line: `follow dist height yaw pitch smooth bounds deadzone`
  or `at look`, then `fov zoom orbit`. `at` is written with two numbers when `z` is `0`.
- **The first `cam` line** is the active camera when the scene starts. Camera ids are separate
  from entity ids (`cam faro at(10,6,-4) look=faro` is valid), and each camera id appears once
  in a file.
- **Validation:** ranges and `follow`/`at` combinations are checked on the line; entity
  references, mode compatibility (non-default 3D options in 2D or 2D options in 3D), and
  `at` != `look` (in 3D) are checked at the end of the file or patch.
- **Patches:** `cam <id> …` creates or replaces the camera in place; `cam <id> none` removes
  it. Deleting an entity named by a camera, or a camera used by a rule, fails and leaves the
  world untouched.
- **Movement in 3D:** `+ctrl_basic` moves in the directions the active camera sees: `fwd` goes away
  from the camera and `right` to the right of the screen. A `follow` camera uses its `yaw` (plus how
  far the player has turned it, with `orbit`); an `at` camera, the direction it looks in. Without
  `cam`, with an `at` camera that looks straight down, or when the entity it looks at is gone, `fwd`
  is −Z and `right` is +X. During a transition the new camera already decides. The tilt, the
  smoothing and the shake never change the game.
- **Rules & saves:** rules switch the active camera with `camera(<id> [s])` and trigger camera
  shake with `shake(<s>)` (§3b). Changing scene (`goto`) starts with the new scene's first
  camera. Saved games store `cam <id>` when the active camera is not the first (§3h).
- Filtered DSL views (`get_dsl_slice(filter)`) omit `cam` lines, like `var` and `input`.

## 3k. Sounds
```text
scene isla mode=2d bg=#87ceeb music=tema.ogg vol=0.6
on touch(:heroe :moneda) -> destroy(other), sound(moneda.wav vol=0.5)
```
- **Files:** `.ogg` (Vorbis) or `.wav`, relative to `assets/`, with the path rules of `img(...)`
  (§3d). `vol` goes from `0` to `1` and is only written when it is not `1`.
  A `.wav` holds plain samples (PCM of 8 to 32 bits, or 32-bit float); Opus and compressed `.wav`
  files don't play.
- **Music** belongs to the scene and repeats. In a patch, `scene music=<file>` replaces the file
  and the volume, `scene vol=<v>` changes only the volume (an error without music) and
  `scene music=none` removes it.
- **`sound(...)`** is a rule action (§3b): it plays the file once.
- **`sfx(...)`** goes on `e`, `def` and `p`: at least one of `jump=` (the controller really jumps),
  `land=` (a `+dyn` body touches the ground after falling at 2 units/s or more, about 0.2 units)
  and `hurt=` (it really loses health, not while invulnerable), with one `vol=` for all. A new
  `sfx(...)` replaces the whole previous one; `-sfx` removes it. On a copy it is an override.
- `simulate` lists what would be heard and ends with `; missing sounds: a.ogg` when a sound of the
  scene is not in `assets/` or cannot be played.
- The simulation only says what should be heard: with or without sounds, a game plays the same.

## 3l. On-Screen Interface (`ui`)
Not drawn yet by Play.

```text
ui marcador text(Monedas: {monedas} de {monedas.max})
ui vida bar(hp) top-right
ui titulo text(La isla del faro) center size=64
ui jugar button(Jugar) -> goto(nivel1)
ui seguir button(Seguir) screen=pause
ui otra button(Otra vez) screen=lost -> restart
```

```text
ui <id> <kind> [<place>] [at(x,y)] [size=N] [w=N] [col(#rrggbb)] [screen=pause|won|lost] [-> <action>[, …]]
```

- **Ids** follow the variable name rules (letters, digits and `_`, not starting with a digit),
  are independent of entity ids, and appear once per scene.
- **Kinds:**
  - `text(<text>)` — label. Accepts accents, `ñ`, `¿¡`, spaces and balanced parentheses;
    leading and trailing spaces are trimmed, internal spaces are kept.
  - `bar(<var>)` — progress bar for `hp` (always valid) or a scene variable that has `max`.
  - `button(<text>)` — clickable button with the same text rules, followed by `-> <action>[, …]`.
    Only `screen=pause` buttons may omit `-> …` (clicking them closes the pause screen).
- **Placeholders:** inside `text(...)` or `button(...)`, `{var}` writes the variable's live
  value and `{var.max}` its maximum (`max` required). `{hp}` and `{hp.max}` are the player's
  health (as in `keep`), writing `0` when no player has `+hp`; a scene variable named `hp` is
  shadowed by player health. Unclosed/stray braces or missing variables are errors.
- **Place:** `top-left`, `top`, `top-right`, `left`, `center`, `right`, `bottom-left`,
  `bottom`, `bottom-right`. Default is `top-left` for `text` and `bar` on the game screen, and
  `center` for buttons and for everything on other screens.
- **Layout & sizes** are in pixels of a 720-high design view (scaled with the viewport):
  - Without `at(x,y)`, items in the same place and screen stack into a column in file order.
    With `at(x,y)`, the item leaves the column and sits at offset `(x, y)` from `place` (`x`
    right, `y` down).
  - `size` (`8` to `200`): font height (default `24`) or bar thickness (default `18`).
  - `w` (`16` to `1280`): bar width (default `200`), button minimum width (default `260`), or
    text wrap width (no default; wraps at the viewport edge).
  - `col(#rrggbb)`: default `#f4f4f8` for text, `#ff4d6d` for bars, `#2f5fd0` for buttons.
- **Screens:** omit `screen=` for the game screen, or set `screen=pause|won|lost`.

| Screen | When shown | Default (when the scene has no `ui` for it) |
| --- | --- | --- |
| game (default) | while playing | hearts and scene variables |
| `pause` | Escape or Start | "Pause", Resume, (Full screen), Start again, Quit |
| `won` / `lost` | after `win` / `lose` | "You won!" / "You lost", Play again, Quit |

- **Actions & pressing:** the same actions as rules (§3b), with `self` as the player. Only
  buttons take `-> …`; `other` is an error (`a button has no 'other'`). Pressing a button runs
  between ticks: it emits `click(<id>)`, runs its actions (failures report
  `failed(button <id>: <reason>)`; deaths trigger `dead(...)` on the next tick), and settles
  `save`, `load`, `goto` and `autosave` in the order of §3h. Unlike rules, a button's `goto`
  also works when the game is `won` or `lost`, and a player health of `0` is not kept by
  `keep hp` (the new scene's own health applies, while kept variables still pass). Buttons
  on `screen=pause` can be pressed on any screen; others only on their own screen.
- **Canonical order** inside the line is the one above; options may appear in any order when
  parsing (duplicates fail), and default values are omitted on serialization.
- **Validation & patches:** references (variables, `max`, entities, cameras, elements) are
  checked at the end of the file or patch. `ui <id> …` creates or replaces the item in place;
  `ui <id> none` removes it (patches only). Filtered DSL views (`get_dsl_slice(filter)`) omit
  `ui` lines, like `var`, `input` and `cam`.

## 4. Atomic Patches (`apply_patch`)
AI agents modify the world using atomic one-line commands (or multi-line patch batches):
- **Add entity:** `e <id> @<primitive>(...) at(...) ...`
- **Add a copy:** `e <id> :<element> at(...) [overrides...]`
- **Patch entity:** `p <id> [@shape(...)] [at(x,y,z)] [rot(x,y,z)] [col(#hex)] [img(...)|-img] [mdl(...)|-mdl] [sfx(...)|-sfx] [v=<speed>] [+comp] [-comp]`
  - `@box(w,h,d)` / `@sphere(r)` / `@rect(w,h)` / `@circle(r)` replaces the entity's shape.
  - `img(...)` sets the image; `-img` removes it. `mdl(...)` / `-mdl` do the same for the model
    and `sfx(...)` / `-sfx` for its sounds.
  - `v=<speed>` updates patrol speed (if entity has `+patrol`) or controller speed.
  - `-<comp>` removes a component or tag (e.g. `-col`, `-patrol`, `-dyn`).
  - On a copy, these become overrides of its element.
- **Link to an element:** `p <id> :<element>` (see §3c).
- **Define or replace an element:** `def <name> ...` (see §3c).
- **Delete entity:** `d <id>`
- **Delete element:** `d :<name>` (copies are kept as plain entities)
- **Share an element:** `share <name>` (every scene of the game can use it; see §3f)
- **Scene config:** `scene <name> [mode=2d|3d] [bg=#rrggbb] [music=<file>|none] [vol=<0..1>]`
- **Variable:** `var <name>=<n> [max=<n>]` (create or replace), `var <name> none` (remove)
- **Input action:** `input <action>=<key>,<key>…` (create or replace), `input <action>=` (remove / reset; see §3i)
- **Camera:** `cam <id> ...` (create or replace in place), `cam <id> none` (remove; see §3j)
- **Interface:** `ui <id> ...` (create or replace in place), `ui <id> none` (remove; see §3l)
- **Rule:** `on <event> -> <action>[, <action>…]` or `on <event> -> none` (see §3b)

Patches are **atomic**: if any line fails, nothing is applied and the error names the line.
The patch summary counts elements, variables, input actions, cameras and interface items too
(`defs:N`, `vars:N`, `inputs:N`, `cams:N`, `ui:N`). Camera, rule and interface references
are checked after all lines, so a patch may declare a camera or variable before or after what uses it.

### Assets over MCP
- `list_assets([dir])` lists the PNG files, `.glb` models and `.ogg`/`.wav` sounds in the scene's `assets/` folder
  (or `dir`), e.g. `heroe.png 64x16`, `casa.glb model 2 meshes, 2.2x1.5x1.2` (width × height ×
  depth in meters), `salto.wav sound 0.4s`, or `invalid PNG` / `invalid GLB` / `invalid sound` for
  files that cannot be used. Use it before writing `img(...)`, `mdl(...)` or a sound.
- `make_model(name, code?, preview?)` builds a model with Sculta (a separate program) and
  saves it as `assets/<name>.glb`. Without `code` it returns the Sculta-Pipe language
  reference. It returns a one-line report with the size; it returns an image only with
  `preview: true`. It never overwrites a `.glb` that Sculta did not make.
- `capture_frame` loads images from the same folder and appends
  `; missing assets: a.png, ...` when some `img(...)` file cannot be drawn. Pass `camera: "<id>"`
  to render from one of the scene's `cam` lines instead of the default view.

## 5. Scripted Input (headless play-testing)
`simulate(ticks, inputs)` (MCP) and `motor-cli run --inputs` accept comma-separated segments
`<from>-<to>:<keys>` (inclusive) or `<tick>:<keys>`, with ticks relative to the start of the run
and input actions joined by `+`: the built-in ones (`left|right|fwd|back|jump|attack|interact|pause`)
or the scene's own (§3i). `act`, `up` and `down` still mean `interact`, `fwd` and `back`. An
action the starting scene does not have is an error that lists the ones it has:
```text
0-500:right,60-70:jump
```
`look(<whole degrees>)` goes with the actions and says how far the player has turned an `orbit`
camera (§3j): `0-200:fwd+look(90)`. When several segments have one, the last wins; without any it is 0.

`click(<button id>)` presses a button of the interface right before that tick:
`10:click(jugar),200:click(volver)`. It accepts `+` and several clicks on the same tick (in
script order), and requires a single tick (a range like `30-40:click(jugar)` is an error).
Clicks are not checked against the starting scene (the button may live in another scene), and
after the game ends the loop skips ticks but keeps advancing while clicks remain at or after
the current tick. Pressing a missing button or one on another screen reports
`failed(click(<id>): <reason>)`; `screen=pause` buttons work on any screen.

Over MCP and Studio's assistant, `simulate` always plays a **copy** of the scene: the scene
itself never changes, so testing again needs no reload, and `save`/`load` use a fresh
in-memory store per try (without a saved scene folder, pending requests report
`save(...) not followed` / `load(...) not followed`). `tries: ["0-599:right", "0-599:right,10-14:jump"]`
runs several scripts from the same start in one call and returns one line per try. Every result
ends with where each `+ctrl_basic` entity stopped, e.g. `; end: player pos=(-3,0.5) grounded=true`.
`motor-cli run` also uses in-memory saves by default; pass `--saves <dir>` to persist `.save`
files across runs.

Rule and button effects are listed compactly: `click(<id>)`, `var(monedas=3)` (last value only), `destroyed(id)`,
`spawned(id)`, `interact(a->b)`, `hurt(id 2/3)`, `dead(id)`, `failed(<event>: <reason>)`,
`scene(<name>)` (moved to another scene), `saved(<slot>)`, `loaded(<slot> <scene>)` (with
`skipped=<n>` when entries were skipped), `camera(<id>)`, `shake(<s>)`, `sound(<file>)`,
`restart`, `quit`.
`inspect_world_summary` adds ` vars:monedas=2,tiempo=28`, ` cams:principal*,faro` (`*`
marks the active camera), ` ui:marcador,vida` / ` buttons:jugar` (for the current screen,
each omitted when empty) and ` music:tema.ogg`, and `get_entity` adds ` hp=2/3` (and ` invuln` while invulnerable)
and ` sfx=jump:salto.wav,hurt:ay.wav`.

## 6. Examples
A 3D scene with plain entities:
```text
scene demo mode=3d bg=#121218
e floor @box(20,1,20) at(0,-0.5,0) col(#2a2a35) +static +col
e player @box(1,2,1) at(0,2,0) col(#4cc9f0) +dyn +col +ctrl_basic
e plat1 @box(4,0.5,2) at(4,1.5,0) col(#f72585) +col +patrol(4,1.5,0..8,1.5,0 v=2.5)
e goal @sphere(0.8) at(10,2,0) col(#ffd166) +static +col +goal
on goal -> win
on oob -> respawn
```

A 2D scene with elements and images (`examples/sprites/escena.dsl`, images in
`examples/sprites/assets/`):
```text
scene sprites mode=2d bg=#1d2b3a
def suelo @rect(1,1) col(#3a5a40) +static +col
def heroe @rect(1,1) col(#4cc9f0) img(heroe.png frames=4) +dyn +col +ctrl_basic
def murcielago @rect(1,1) col(#7b2cbf) img(murcielago.png frames=2 fps=6) +hazard
def moneda @circle(0.4) col(#ffd166) img(moneda.png frames=2 fps=4) +goal
e piso :suelo at(0,-0.5) @rect(12,1)
e plataforma :suelo at(3.5,1.5) @rect(3,0.5)
e jugador :heroe at(-5,0.5)
e bat1 :murcielago at(-2.5,0.6) +patrol(-2.5,0.6,0..0.5,0.6,0 v=1.5)
e moneda1 :moneda at(4,2.6)
on goal -> win
on hazard -> respawn
on oob -> respawn
```

Game logic in 2D (`examples/logica/monedas.dsl`; won with `0-400:right,40-45:act`) and in a
top-down 3D game with no gravity or jumping (`examples/logica/vista_superior.dsl`; won with
`0-47:right,48-160:fwd`): the controller moves an entity without `+dyn` freely on X/Z.
