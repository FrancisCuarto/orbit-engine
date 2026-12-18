# AIFENGINE DSL v0.1 Specification

AIFENGINE's DSL is an ultra-compact, line-oriented declarative format designed for **minimum token consumption** by AI agents and instant human readability.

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
e <id> @<primitive>(<params>) at(<x>,<y>[,<z>]) [rot(<x>,<y>,<z>)] [col(#rrggbb)] [+components...]
```

### Primitives (`@<primitive>(...)`)
- `@box(w,h,d)` — 3D axis-aligned box with full dimensions `(w, h, d)`.
- `@sphere(r)` — 3D sphere with radius `r`.
- `@rect(w,h)` — 2D rectangle with full dimensions `(w, h)`.
- `@circle(r)` — 2D circle with radius `r`.

### Spatial & Visual Attributes
- `at(x,y,z)` or `at(x,y)` — World position (2D defaults `z = 0`).
- `rot(x,y,z)` — Euler rotation in degrees, XYZ order (default `0,0,0`). Physics uses the
  axis-aligned box that encloses the rotated shape (no oriented collisions).
- `col(#rrggbb)` — Albedo hex color (default `#cccccc`).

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

## 4. Atomic Patches (`apply_patch`)
AI agents modify the world using atomic one-line commands (or multi-line patch batches):
- **Add entity:** `e <id> @<primitive>(...) at(...) ...`
- **Patch entity:** `p <id> [@shape(...)] [at(x,y,z)] [rot(x,y,z)] [col(#hex)] [v=<speed>] [+comp] [-comp]`
  - `@box(w,h,d)` / `@sphere(r)` / `@rect(w,h)` / `@circle(r)` replaces the entity's shape.
  - `v=<speed>` updates patrol speed (if entity has `+patrol`) or controller speed.
  - `-<comp>` removes a component or tag (e.g. `-col`, `-patrol`, `-dyn`).
- **Delete entity:** `d <id>`
- **Scene config:** `scene <name> [mode=2d|3d] [bg=#rrggbb]`
- **Rule:** `on <event> -> <action|none>`

Patches are **atomic**: if any line fails, nothing is applied and the error names the line.

## 5. Scripted Input (headless play-testing)
`simulate(ticks, inputs)` (MCP) and `motor-cli run --inputs` accept comma-separated segments
`<from>-<to>:<keys>` (inclusive) or `<tick>:<keys>`, with ticks relative to the start of the run
and keys `left|right|fwd|back|jump` joined by `+`:
```text
0-500:right,60-70:jump
```

## 6. Example
```text
scene demo mode=3d bg=#121218
e floor @box(20,1,20) at(0,-0.5,0) col(#2a2a35) +static +col
e player @box(1,2,1) at(0,2,0) col(#4cc9f0) +dyn +col +ctrl_basic
e plat1 @box(4,0.5,2) at(4,1.5,0) col(#f72585) +col +patrol(4,1.5,0..8,1.5,0 v=2.5)
e goal @sphere(0.8) at(10,2,0) col(#ffd166) +static +col +goal
on goal -> win
on oob -> respawn
```
