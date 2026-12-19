# Orbit Engine DSL v0.1 Specification

Orbit Engine's DSL is an ultra-compact, line-oriented declarative format designed for **minimum token consumption** by AI agents and instant human readability.

## 1. General Rules
- Lines starting with `#` or empty lines are ignored.
- Whitespace separates tokens; no JSON braces, quotes, or boilerplate are needed.
- Default values are omitted on serialization when they match defaults (e.g. `rot(0,0,0)`).

## 2. Scene Header
```text
scene <name> [mode=2d|3d] [bg=#rrggbb]
```
- `name`: Semantic scene identifier (default: `untitled`).
- `mode`: `2d` or `3d` (default: `3d`).
- `bg`: Hex background color (default: `#121218`).

## 3. Entity Declaration
```text
e <id> @<primitive>(<params>) at(<x>,<y>[,<z>]) [rot(<x>,<y>,<z>)] [col(#rrggbb)] [img(...)] [+components...]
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
- `img(<file>.png [frames=N] [fps=F])` — Draw a PNG instead of the flat color (see §3d).

### Components (`+...`)
- `+static` — Immovable static body.
- `+dyn` — Dynamic body affected by gravity and velocity.
- `+col` — Enables AABB collision detection and resolution.
- `+ctrl_basic` — Player controller (speed 5, jump 7). Reads per-tick input: left/right on X,
  fwd/back on Z (3D only), jump when grounded. Studio maps WASD/arrows + Space; headless runs
  use scripted input (see §5).
- `+patrol(x1,y1,z1..x2,y2,z2 v=<speed>)` — Deterministic back-and-forth patrol between two points at `speed` units/sec.
- `+goal` / `+hazard` / `+<custom>` — Semantic gameplay tags. An actor (`+dyn` or
  `+ctrl_basic`) overlapping a `+goal` / `+hazard` emits `goal(...)` / `hazard(...)` events.

Dynamic bodies standing on a moving (`+patrol`) collider are carried along with it.

## 3b. Gameplay Rules
```text
on <goal|hazard|oob> -> <win|lose|respawn>
```
- `win` / `lose` end the game (`status=won|lost`); the simulation stops advancing.
- `respawn` moves the actor back to its spawn (`at(...)` of its declaration or last `p ... at(...)`).
- At most one rule per event; a new rule replaces the old one. `on <event> -> none` removes it.
- `oob` fires when an actor falls below `y = -50`.

## 3c. Elements (`def`) and Copies
An **element** is a reusable kind of thing in the game (the hero, a bat, a coin). Define it
once, then place as many **copies** as you want:
```text
def <name> @<primitive>(...) [col(#rrggbb)] [img(...)] [+components...] [+tags...]
e <id> :<name> at(<x>,<y>[,<z>]) [rot(...)] [overrides...] [+patrol(...)]
```
- `<name>`: any text without spaces or parentheses that does not start with `+ - @ # :`
  (e.g. `heroe`, `murcielago_rojo`).
- A `def` holds what every copy shares: shape, color, image, components and tags.
  Position, rotation and `+patrol` belong to each copy, so `at`, `rot`, `+patrol`, `-<x>` and
  `:<x>` are rejected inside a `def`.
- In a file, a `def` must come before the copies that use it, and each name is defined once.
  A copy of an unknown element is an error that names the line.
- **Overrides** on a copy are only the differences from its element: `@shape(...)`,
  `col(...)`, `img(...)` or `-img` (no image), `+comp`/`-comp`, `+tag`/`-tag`.

**Inheritance rules**
- A copy is "element + its overrides". The serializer writes only the overrides, in this order:
  shape, `col`, `img`/`-img`, components, removed tags, added tags.
- Replacing a `def` (sending `def` again for an existing name) updates every copy: each copy
  keeps its own overrides and takes everything else from the new definition.
- `p <id> :<name>` links an entity to an element and resets it to the element (position,
  rotation and patrol are kept).
- `d :<name>` deletes the element. Its copies stay in the scene as plain entities with the
  same look and behavior.

The scene file is written in this order: `scene`, `def` lines, `e` lines, `on` rules.

## 3d. Images (`img`)
```text
img(<file>.png [frames=N] [fps=F])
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
- If the file is missing or is not a valid PNG, the entity is drawn with its shape and color
  and the renderer reports the file as missing. Physics never depends on the image.

## 4. Atomic Patches (`apply_patch`)
AI agents modify the world using atomic one-line commands (or multi-line patch batches):
- **Add entity:** `e <id> @<primitive>(...) at(...) ...`
- **Add a copy:** `e <id> :<element> at(...) [overrides...]`
- **Patch entity:** `p <id> [@shape(...)] [at(x,y,z)] [rot(x,y,z)] [col(#hex)] [img(...)|-img] [v=<speed>] [+comp] [-comp]`
  - `@box(w,h,d)` / `@sphere(r)` / `@rect(w,h)` / `@circle(r)` replaces the entity's shape.
  - `img(...)` sets the image; `-img` removes it.
  - `v=<speed>` updates patrol speed (if entity has `+patrol`) or controller speed.
  - `-<comp>` removes a component or tag (e.g. `-col`, `-patrol`, `-dyn`).
  - On a copy, these become overrides of its element.
- **Link to an element:** `p <id> :<element>` (see §3c).
- **Define or replace an element:** `def <name> ...` (see §3c).
- **Delete entity:** `d <id>`
- **Delete element:** `d :<name>` (copies are kept as plain entities)
- **Scene config:** `scene <name> [mode=2d|3d] [bg=#rrggbb]`
- **Rule:** `on <event> -> <action|none>`

Patches are **atomic**: if any line fails, nothing is applied and the error names the line.
The patch summary counts elements too (`defs:N`).

### Assets over MCP
- `list_assets([dir])` lists the PNG files in the scene's `assets/` folder (or `dir`) with
  their size, e.g. `heroe.png 64x16`, or `invalid PNG` for broken files. Use it before writing
  `img(...)`.
- `capture_frame` loads images from the same folder and appends
  `; missing assets: a.png, ...` when some `img(...)` file cannot be drawn.

## 5. Scripted Input (headless play-testing)
`simulate(ticks, inputs)` (MCP) and `motor-cli run --inputs` accept comma-separated segments
`<from>-<to>:<keys>` (inclusive) or `<tick>:<keys>`, with ticks relative to the start of the run
and keys `left|right|fwd|back|jump` joined by `+`:
```text
0-500:right,60-70:jump
```

Over MCP, `simulate` always plays a **copy** of the scene: the scene itself never changes, so
testing again needs no reload. `tries: ["0-599:right", "0-599:right,10-14:jump"]` runs several
scripts from the same start in one call and returns one line per try. Every result ends with
where each `+ctrl_basic` entity stopped, e.g. `; end: player pos=(-3,0.5) grounded=true`.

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
