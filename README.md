# AIFENGINE — AI-First 2D/3D Native Engine (MVP v0.1)

A native Rust 2D/3D engine built from scratch for **Linux** (Vulkan + Wayland/X11) and **Windows** (DX12/Vulkan + Win32), designed for **minimum AI token consumption** and human direction via an **Intent Board** and **Play & Pin Viewport**.

## Architecture

- **`motor-core`** ([crates/motor-core](crates/motor-core)): Deterministic ECS, DSL v0.1 parser/serializer (with reusable **elements** — `def` + linked copies), atomic patch engine (`apply_patch`), AABB physics + patrol simulation, and symbolic spatial probes (`probe_spatial`).
- **`motor-render`** ([crates/motor-render](crates/motor-render)): Native `wgpu` 2D/3D renderer with WGSL shaders, PNG sprites with sprite-sheet animation (hot-reloaded from `assets/`), 2D/3D camera switching, ray-AABB entity picking, render-to-texture for `motor-studio`, and on-demand headless PNG export.
- **`motor-cli`** ([crates/motor-cli](crates/motor-cli)): Headless CLI runner (`motor-cli run`) and **MCP (Model Context Protocol)** server over `stdio` (`motor-cli mcp`).
- **`motor-studio`** ([crates/motor-studio](crates/motor-studio)): Native desktop app (`winit` + `wgpu` + `egui`, zero WebView) featuring the **Intent Board** (`intent.ir.txt`), **Play & Pin Viewport** (`pin_feedback.json`), and live `.dsl` **Hot-Reload**.

## Build & Test

```bash
# Check entire workspace
cargo check --workspace --all-targets

# Run all unit & integration tests
cargo test --workspace

# Run a DSL scene headless for 600 ticks
cargo run -p motor-cli -- run examples/minigame.dsl --ticks 600

# Play-test it with scripted input (wins at tick ~127)
cargo run -p motor-cli -- run examples/minigame.dsl --ticks 600 --inputs "0-500:right,60-70:jump"

# Play-test the sprites example (elements + PNG animations; wins at tick ~98)
cargo run -p motor-cli -- run examples/sprites/escena.dsl --ticks 600 --inputs "0-300:right,15:jump"

# Measure DSL vs JSON sizes
cargo run -p motor-core --example token_bench

# Launch the native desktop Studio (with optional hot-reloaded .dsl file)
cargo run -p motor-studio -- examples/minigame.dsl
```

Studio has four tabs: **Escena** (viewport, entity list, inspector, game rules), **Elementos** (game elements and their PNG images: import, sprite-sheet animation, place linked copies), **Ideas** (Intent Board) and **Ayuda** (in-app help). Images live in an `assets/` folder next to the scene file and are tracked by git. **📂 Abrir…** opens another scene file. Every edit is undoable (Ctrl+Z) and saved with Ctrl+S; **Play** tests the game (WASD/arrows + Space) and **Reset** restores the scene as it was before Play. Notes for the AI (`pin_feedback.json`) and the Intent Board export (`intent.ir.txt`) are written next to the open scene file. See the **[Studio user guide (Spanish)](docs/studio.md)**.

> **Linux system dependencies:** `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libvulkan-dev` (plus a Vulkan driver or `mesa-vulkan-drivers`).

## Connecting Claude Code / MCP Clients

Build the release binary:
```bash
cargo build --release -p motor-cli
```

Register the MCP server with Claude Code:
```bash
claude mcp add aifengine -- /absolute/path/to/target/release/motor-cli mcp
```

Or add to `.mcp.json`:
```json
{
  "mcpServers": {
    "aifengine": {
      "command": "/absolute/path/to/target/release/motor-cli",
      "args": ["mcp"]
    }
  }
}
```

### Available MCP Tools
- `load_scene(path)` / `save_scene(path)`
- `get_dsl_slice(filter?)`
- `apply_patch(patch_str)`: atomic, all lines or none (scene/def/e/p/d/on)
- `simulate(ticks, dt?, inputs?)`: scripted input for headless play-testing; stops on win/lose
- `probe_spatial()` / `get_entity(id)`
- `get_feedback(dir?, clear?)`: reads Studio pins + Intent Board
- `list_assets(dir?)`: PNG files in the scene's `assets/` folder with their sizes (for `img(...)`)
- `capture_frame(width?, height?, out_path?)`: returns the PNG inline as MCP image content and lists missing images

The server negotiates MCP protocol revisions `2025-11-25`, `2025-06-18`, `2025-03-26` and `2024-11-05`.

## Documentation
- [Notes for AI agents working on AIFENGINE](CLAUDE.md)
- [Studio user guide (Spanish)](docs/studio.md)
- [Branches & release workflow (Spanish)](CONTRIBUTING.md)
- [DSL v0.1 Specification](docs/dsl-spec.md)
- [Token Benchmark](docs/token-benchmark.md)
- [Cross-Platform CI Workflow](.github/workflows/build.yml)
