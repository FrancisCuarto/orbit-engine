# 3D models (glTF/GLB) and models made by the AI with Sculta — design

Date: 2026-12-18 · Roadmap item: F9 (`2026-12-18-godot-parity-roadmap.md`) · Branch:
`feature/modelos-3d`

## Intent

3D scenes are only colored boxes and spheres today. People who don't program must be able to
use real 3D models: their own (dropped into `assets/` like PNGs) or, when they have none,
models the AI makes for them with Sculta. The owner's words: "que se puedan importar modelos
3D, de la misma forma que se pueden poner assets personalizados. Y los modelos 3D (si no los
pone el desarrollador) debería crearlos la IA con Sculta."

## Goals

- `mdl(<file>.glb)` on entities, elements and copies, like `img(...)`: an **appearance**. The
  shape (`@box`, `@sphere`, …) stays the physical body; physics never reads the model.
- Models from `assets/` drawn with their meshes, node transforms, base color and base color
  texture.
- A missing or broken model never breaks the game: the shape (or the sprite) is drawn and
  the file is reported, exactly like a missing PNG.
- `list_assets` lists models with meshes, clips and size.
- A `make_model` AI tool (MCP and Studio assistant) that runs Sculta, saves
  `assets/<name>.glb`, and returns Sculta's report plus a preview image.
- Studio: import a `.glb` from the Elementos tab, assign it from the inspector, and "fit the
  body to the model" as one undoable patch.

## Non-goals (later roadmap items)

- Skeletal/morph animation and playing glTF clips (F10), parent/child hierarchy (F11),
  PBR lighting beyond base color (F13), oriented or mesh collisions (F12).
- `.gltf` with separate `.bin`/image files: only self-contained `.glb`.
- Shipping the Sculta binary inside an installer: decided with F1 (export/packaging).

## Anti-goals

- A model that changes physics or simulation results (determinism and headless runs must
  not depend on any asset).
- Linking Sculta into Orbit Engine (Sculta is GPL-3.0; Orbit Engine is a closed commercial
  product). Sculta is only ever run as a separate program.
- The AI overwriting a model the developer made.

## DSL

```text
mdl(<file>.glb [fit=contain|stretch|none])
```

- Path rules as for `img`: relative to `assets/`, no `..`, spaces, parentheses, `\` or `:`;
  extension `.glb` (any case).
- `fit=contain` (default, not written): uniform scale so the model's bounding box fits the
  shape's extent, centered on it. `stretch`: per-axis scale to fill it. `none`: the model at
  its own size, its origin at the entity position.
- Shape extent: `@box(w,h,d)` → w×h×d; `@sphere(r)` → 2r cube; `@rect(w,h)` → w×h×min(w,h);
  `@circle(r)` → 2r cube. Entity `rot` and scale apply on top.
- Canonical token order: after `img(...)`. Allowed in `e`, `def` and `p`; copies override
  with `mdl(...)` or `-mdl`; patch `p <id> mdl(...)` / `p <id> -mdl`.
- When both `img` and `mdl` are present and the model loads, the model is drawn.
- Probes show ` mdl=<file>`.

## Approaches considered

1. **`mdl(...)` as appearance over the existing shape** (chosen; the roadmap's proposal).
   Physics, probes and determinism stay untouched; a missing file degrades to the shape.
2. **`@model(file)` as a new shape** (my first sketch). Simpler to write, but physics would
   need the model's size, making the simulation depend on a file. Rejected.
3. **Link Sculta as a library** to model inside the engine. Fastest calls, but GPL-3.0 would
   force Orbit Engine to be GPL. Rejected; Sculta runs as a separate executable.

## How it is built

- `motor-core`: `ModelRef { file, fit: ModelFit }` on `Entity` and `ElementDef`
  (`model: Option<ModelRef>`); parse/format/patch/overrides; `assets.rs` gains
  `validate_asset_path` per extension, `glb_info(bytes) -> Option<GlbInfo>` (meshes,
  animations, bounding size from POSITION accessor min/max and node transforms, reading only
  the GLB JSON chunk; `serde_json` becomes a normal dependency of `motor-core`), and
  `list_assets(dir)` returning PNGs and GLBs.
- `motor-render`: `gltf` crate (MIT/Apache-2.0) in a `ModelCache` like `TextureCache`.
  Each primitive becomes a GPU mesh with node transforms baked in, its base color factor and
  optional base color texture; draws reuse the existing pipeline (index format per draw).
- `motor-tools`: `make_model { name, code }` in both tool sets. `name` is `[a-z0-9_-]{1,40}`;
  the file is `assets/<name>.glb`. It refuses to overwrite a `.glb` that Sculta did not make
  (checked from the GLB `asset.generator`). Sculta is found at `ORBIT_ENGINE_SCULTA`, next to
  the running executable, or on `PATH`; when absent the tool says so plainly. Runs
  `sculta eval --strict --scene --out <tmp>.glb --render <tmp>.png` with the code on stdin and
  a 60 s limit; only a successful run moves the file into `assets/`.
- `motor-studio`: library lists models; "Importar modelo 3D…" copies a `.glb` into `assets/`;
  inspector and Elementos get a model picker (`mdl` patch) and "Ajustar el cuerpo al modelo"
  (shape patch with the model's proportions); the Agentes tab says whether Sculta was found.
- Example `examples/modelos/` with models we made with Sculta.

## Left to the builder

Exact widget layout, error wording (Spanish, tú, no jargon), test fixtures.
