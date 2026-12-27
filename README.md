<div align="center">
  <img src="docs/assets/orbit-engine-banner.svg" alt="Orbit Engine — AI-First 2D/3D Native Engine" width="100%" />

  <br /><br />

  <p>
    <a href="https://www.rust-lang.org/"><img src="https://img.shields.io/badge/Rust-100%25_Native-09090b?style=flat-square&logo=rust&logoColor=white" alt="Rust" /></a>
    <a href="https://wgpu.rs/"><img src="https://img.shields.io/badge/Renderer-wgpu_24_(Vulkan_%2F_DX12)-2171cc?style=flat-square" alt="wgpu 24" /></a>
    <a href="https://modelcontextprotocol.io/"><img src="https://img.shields.io/badge/Protocol-MCP_stdio-1c882d?style=flat-square" alt="MCP Native" /></a>
    <a href=".github/workflows/build.yml"><img src="https://img.shields.io/badge/Platforms-Linux_%7C_Windows_%7C_macOS-3f3f46?style=flat-square" alt="Linux, Windows & macOS" /></a>
    <a href="LICENSE"><img src="https://img.shields.io/badge/License-Apache--2.0-1c882d?style=flat-square" alt="Apache-2.0 license" /></a>
    <a href="https://ivorbitgames.online"><img src="https://img.shields.io/badge/Studio-IV_Orbit-2171cc?style=flat-square" alt="IV Orbit" /></a>
  </p>

  <p>
    <strong><a href="#download">Download</a></strong> &middot;
    <strong><a href="#why-orbit-engine">Why Orbit Engine</a></strong> &middot;
    <strong><a href="#scene-dsl--token-efficiency">DSL &amp; Tokens</a></strong> &middot;
    <strong><a href="#architecture">Architecture</a></strong> &middot;
    <strong><a href="#quickstart-build-from-source">Quickstart</a></strong> &middot;
    <strong><a href="#orbit-engine-studio">Studio</a></strong> &middot;
    <strong><a href="#connecting-ai-agents-mcp">MCP Setup</a></strong> &middot;
    <strong><a href="#documentation">Docs</a></strong>
  </p>
</div>

---

**Orbit Engine** is a 100% native Rust 2D/3D game engine (zero WebView, zero browser runtime) engineered from first principles for two users working side by side:

- **AI Agents** — operating on an ultra-compact declarative DSL, **atomic patches**, deterministic headless play-testing, and symbolic spatial probes that cut token usage by **10×–100×**.
- **Creators & Non-Programmers** — building and iterating visually inside **Orbit Engine Studio**, a fast native desktop editor with live `.dsl` hot-reload, reusable animated elements, an Intent Board, and direct viewport pinning.

<div align="center">
  <a href="https://ivorbitgames.online/videos/orbit-engine-trailer-en.mp4"><img src="docs/assets/nova-gameplay.gif" alt="Nova, a 2D platformer made with Orbit Engine" width="720" /></a>
  <br />
  <a href="https://ivorbitgames.online/videos/orbit-engine-trailer-en.mp4"><strong>▶ Watch the 51-second trailer</strong></a>
  <br />
  <sub><strong>Nova</strong>, the demo game that comes with Orbit Engine. Every level is a short text scene you can read.</sub>
</div>

---

## Download

| System | Installer | Notes |
| :--- | :--- | :--- |
| **Windows** 10 / 11 | [OrbitEngine-Windows-Setup.exe](https://github.com/FrancisCuarto/orbit-engine/releases/latest/download/OrbitEngine-Windows-Setup.exe) | No administrator rights needed |
| **macOS** 11+ | [OrbitEngine-macOS.dmg](https://github.com/FrancisCuarto/orbit-engine/releases/latest/download/OrbitEngine-macOS.dmg) | Apple Silicon and Intel |
| **Linux** (any) | [OrbitEngine-Linux.AppImage](https://github.com/FrancisCuarto/orbit-engine/releases/latest/download/OrbitEngine-Linux.AppImage) | `chmod +x`, then open it |
| **Ubuntu / Debian** | [OrbitEngine-Linux.deb](https://github.com/FrancisCuarto/orbit-engine/releases/latest/download/OrbitEngine-Linux.deb) | `sudo apt install ./OrbitEngine-Linux.deb` |

Each installer includes Orbit Engine Studio, the `motor-cli` tool for AI agents and the example
games, which Studio copies to `Documents/Orbit Engine/Examples` the first time it opens. Every
version, with checksums, is in [Releases](https://github.com/FrancisCuarto/orbit-engine/releases/latest). The programs are not code-signed yet, so Windows
and macOS ask for confirmation the first time.

---

## Why Orbit Engine?

| Traditional Engines | Orbit Engine (AI-First) |
| :--- | :--- |
| Verbose JSON/YAML/`.tscn` scenes rewritten in full on every edit | **Ultra-compact DSL v0.1** edited via single-line **atomic patches** (`apply_patch`) |
| Agents rely on expensive screenshots (`~1,200+` tokens) to verify geometry | **Symbolic spatial probes** (`probe_spatial`) & scripted headless `simulate` runs (`~34–110` tokens) |
| Heavy editor UIs designed around manual scripting and deep inspector trees | **Orbit Engine Studio** — Visual workflow for non-programmers (*Scene, Elements, Ideas, Agents, Help*), in English and Spanish, with full `Ctrl+Z` undo |
| Electron / WebView wrappers with high memory overhead | **Pure Rust** (`wgpu 24` + `winit 0.30` + `egui 0.31`) targeting Vulkan (Linux), DX12/Vulkan (Windows) and Metal (macOS) |

---

## Scene DSL & Token Efficiency

### Compact, Canonical, Human-Readable

```text
# Reusable elements (define once, place linked copies) and game logic
scene sprites mode=2d bg=#161622
var monedas=0
def heroe @rect(1,1) img(heroe.png frames=4) +dyn +col +ctrl_basic +hp(3)
def moneda @circle(0.35) img(moneda.png frames=2 fps=4)
e suelo @rect(18,1) at(0,-2) col(#2a2a35) +static +col
e p1 :heroe at(-5,0)
e m1 :moneda at(4,-0.8)
e meta @rect(1,2) at(8,-1) +goal
on touch(:heroe :moneda) -> destroy(other), add(monedas 1)
on goal -> win
```

Instead of rewriting the file, an AI agent sends an **atomic patch** (all lines succeed or the world stays untouched):

```text
p p1 at(-3,1)
e plat1 @rect(4,0.5) at(0,0.5) col(#f72585) +col +patrol(0,0.5,0..3,0.5,0 v=2.5)
```

### Measured Size & Token Benchmark

Measured via `cargo run -p motor-core --example token_bench` (see full methodology in [`docs/token-benchmark.md`](docs/token-benchmark.md)):

| Scene Size | Orbit Engine DSL | JSON (compact) | JSON (pretty) | Pretty / DSL | `probe_spatial` |
| :---: | :---: | :---: | :---: | :---: | :---: |
| **4 entities** | **312 B** *(~78 tok)* | 1,752 B *(~438 tok)* | 4,070 B *(~1,018 tok)* | **13.0×** | 133 B *(~34 tok)* |
| **100 entities** | **6,830 B** *(~1.7k tok)* | 37,862 B *(~9.5k tok)* | 91,380 B *(~23k tok)* | **13.4×** | 2,199 B *(~550 tok)* |
| **1,000 entities** | **70,525 B** *(~17.6k tok)* | 379,955 B *(~95k tok)* | 913,473 B *(~228k tok)* | **13.0×** | 23,496 B *(~5.9k tok)* |

> An incremental patch like `p plat0 v=4 at(4,2,0)` is **21 bytes (~6 tokens)** — over **4,300× smaller** than rewriting a 100-entity pretty JSON scene.

---

## Architecture

Orbit Engine is organized as a modular 9-crate Cargo workspace (internal crates keep the `motor-*` prefix):

```text
  AI Agent (Claude / GPT / Local) ──stdio MCP──▶ motor-cli ──┐
                                                             ├──▶ motor-tools ──▶ motor-core (ECS, DSL, Physics, Probes)
  Human Creator (Desktop UI) ─────────────────▶ motor-studio ┤                        ▲
       └─ Built-in AI Assistant ──▶ motor-agent ─────────────┘                        │
                                                             └──▶ motor-render (wgpu 24, WGSL, Sprites, Picking)
```

| Crate | Responsibility |
| :--- | :--- |
| **[`motor-core`](crates/motor-core)** | Deterministic ECS, DSL v0.1 parser/serializer, reusable `def` elements & linked copies, atomic patches, AABB physics + patrol, symbolic probes, asset paths. Zero GPU dependencies. |
| **[`motor-audio`](crates/motor-audio)** | Music and sounds of the running game (`rodio`: OGG and WAV). Without a sound device or a file there is silence, never an error; on Linux it needs nothing installed. |
| **[`motor-render`](crates/motor-render)** | Native `wgpu 24` 2D/3D renderer, WGSL shaders, hot-reloaded PNG sprite-sheet animations (`assets/`), 2D/3D camera switching, ray-AABB picking, render-to-texture, and offscreen PNG capture. |
| **[`motor-tools`](crates/motor-tools)** | Shared AI tool definitions and execution layer used identically by both the MCP server and Studio's integrated assistant. |
| **[`motor-agent`](crates/motor-agent)** | Headless multi-provider AI runtime (Anthropic + OpenAI-compatible APIs, and the person's own Claude Code or Codex), SSE streaming, retries, and tool-execution loop (no GPU/UI dependency). |
| **[`motor-cli`](crates/motor-cli)** | Headless CLI runner (`motor-cli run`) with deterministic `--inputs` play-testing and `--saves <dir>` persistence, plus a native **MCP** server over `stdio` (`motor-cli mcp`). |
| **[`motor-player`](crates/motor-player)** | What Studio's Play and exported games share: the fixed-step Play loop, follow camera, keyboard, mouse and gamepad input, on-screen display and window. Its program is the exported game. |
| **[`motor-export`](crates/motor-export)** | Turns a project into a game that opens with a double click on Windows, macOS or Linux, from any of the three (`motor-cli export`). |
| **[`motor-studio`](crates/motor-studio)** | Native desktop app (`winit 0.30` + `egui 0.31` + `wgpu 24`) with visual scene editing, reusable elements, Intent Board, viewport pinning, undo/redo, and `.dsl` hot-reload. |

---

## Quickstart (build from source)

### Prerequisites
- **Rust** stable toolchain (`rustup`)
- **Linux system libraries:** `libxkbcommon-dev`, `libwayland-dev`, `libx11-dev`, `libvulkan-dev` (plus a Vulkan driver or `mesa-vulkan-drivers`), and `libudev-dev` for gamepads

### Build, Test & Run

```bash
# Verify formatting, lints, and full workspace test suite
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Launch Orbit Engine Studio (native desktop app)
cargo run -p motor-studio -- examples/minigame.dsl

# Try the animated 2D sprites & reusable elements demo
cargo run -p motor-studio -- examples/sprites/escena.dsl

# Try the 3D models demo (.glb house, trees and coin made with Sculta)
cargo run -p motor-studio -- examples/modelos/escena.dsl

# Play Nova, the 2D pixel-art demo game: title screen, a long level and an ending
cargo run -p motor-studio -- examples/nova/title.dsl

# Play a two-level game with music and sounds
cargo run -p motor-studio -- examples/sonido/nivel1.dsl

# See the game cameras: one follows the player in 3D, another shows the lighthouse
cargo run -p motor-studio -- examples/camaras/escena.dsl

# Run a headless deterministic play-test with scripted inputs (wins at tick ~127)
cargo run -p motor-cli -- run examples/minigame.dsl --ticks 600 --inputs "0-500:right,60-70:jump"

# Play-test the sprites example headless (wins at tick ~98)
cargo run -p motor-cli -- run examples/sprites/escena.dsl --ticks 600 --inputs "0-300:right,15:jump"

# Play-test the 3D models example headless (wins at tick ~110)
cargo run -p motor-cli -- run examples/modelos/escena.dsl --ticks 600 --inputs "0-300:right"

# Play a three-scene game from its start scene (proyecto.orbit): coins and health carry over
cargo run -p motor-cli -- run examples/proyecto/proyecto.orbit --ticks 900 --inputs "0-195:right,196-899:fwd"

# Play the sound example headless: the events say what would be heard (wins at tick ~182)
cargo run -p motor-cli -- run examples/sonido/proyecto.orbit --ticks 900 --inputs "0-899:right,45:jump"

# Play-test the cameras example: the plate switches to the lighthouse camera and shakes it
cargo run -p motor-cli -- run examples/camaras/escena.dsl --ticks 600 --inputs "0-70:right,310-599:right"

# Input actions: the scene's own "turbo" action (Shift / gamepad B) wins twice as fast
cargo run -p motor-cli -- run examples/controles/escena.dsl --ticks 600 --inputs "0-599:right,5:turbo"
# Play the save/load & autosave example (in-memory saves by default; --saves <dir> persists .save files between runs)
cargo run -p motor-cli -- run examples/guardado/proyecto.orbit --ticks 900 --inputs "$(cat examples/guardado/guion.txt)"
cargo run -p motor-cli -- run examples/guardado/proyecto.orbit --ticks 900 --inputs "$(cat examples/guardado/guion.txt)" --saves /tmp/orbit-saves

# Run the DSL vs. JSON token benchmark
cargo run -p motor-core --example token_bench
```

### Live provider tests (optional)

The test suite never uses real keys or the internet. Before a release, the owner can run the
ignored tests against real providers (the provider charges for them):

```bash
# Claude
export ORBIT_ENGINE_LIVE_ANTHROPIC_KEY=...            # optional: ORBIT_ENGINE_LIVE_ANTHROPIC_MODEL
# Any OpenAI-compatible service
export ORBIT_ENGINE_LIVE_OPENAI_KEY=... ORBIT_ENGINE_LIVE_OPENAI_BASE_URL=... ORBIT_ENGINE_LIVE_OPENAI_MODEL=...

cargo test -p motor-agent --features test-support --test live_tests -- --ignored
```

A test without its variables returns early and says so.

---

## Orbit Engine Studio

**Orbit Engine Studio** is a zero-WebView native editor designed for non-programmers (UI in English and Spanish; it follows your system and you can switch it in the top bar):

- **Projects** — The list of games on this computer, shown when Studio opens without a file. It finds them by itself (read-only, local disks only, in the background) and remembers them.
- **Scene** — Live 2D/3D viewport, entity list, inspector (transform, color, physics, patrol, tags), game rules written as sentences (touch, interact with E, timers, variables, health, go to another scene, save/load), scene variables, **Controls** (keys, mouse and gamepad buttons of each input action, plus your own actions for rules), the **scenes of the game** (levels, what carries over, autosave, **Play game** from the start scene), **Play / Pause / Step / Reset**, and viewport **Pin notes** (`pin_feedback.json`).
- **Elements** — Define reusable game elements once with PNG sprites and horizontal sprite-sheet animations (`assets/`), preview animations live, and place linked copies that preserve per-instance overrides. Elements can be **shared by every scene of a game** (`use elementos.dsl`).
- **Export game…** — Makes a `.zip` for Windows, macOS or Linux, from any of the three, that opens with a double click and needs nothing installed: only the scenes and assets the game uses, never keys, AI notes or ideas.
- **Ideas** — Interactive pan/zoom **Intent Board** to organize entities, rules, and aesthetics as connected cards and export compact `intent.ir.txt` files for AI agents.
- **Assistant** — A side panel where you ask an AI for changes. It works with the plan people already have, without keys, through their own installed Claude Code or Codex (preview); with an API key (Claude, ChatGPT, Gemini, OpenRouter or any OpenAI-compatible service); or with a local model (Ollama, LM Studio). It can only touch the open game, and each reply is one undo step.
- **Agents** — Use your account (install, sign in, ready: one next step at a time), or add, test and remove other AI connections. Keys are kept in the system keychain, never in project or settings files.
- **Help** — Built-in quick guide and keyboard shortcuts (`Ctrl+Z` / `Ctrl+Shift+Z`, `Ctrl+S`, `WASD` + `Space`).
- **Live Hot-Reload** — External edits to `.dsl` files or `assets/*.png` images (e.g., by an AI agent via MCP) automatically refresh in the viewport.

> Read the complete user guide: **[English](docs/studio.en.md)** · **[Español](docs/studio.md)**.

---

## Demo game: Nova

![Nova, the Orbit Engine demo game](docs/assets/nova-demo.png)

**Nova** ([`examples/nova/`](examples/nova/README.md)) is a complete 2D pixel-art platformer
made only with scenes: a title screen, a long level in six areas (hills, an abyss with moving
platforms, a ruined cave, a climb) and an ending. Recover the 3 energy cores to open the
portal. It shows shared elements, tiled images (`img(grass.png tile=2)`), parallax layers
(`parallax=0.15`), depth with `at(x,y,z)`, the follow camera and on-screen display of Play,
walk/jump animations, checkpoints, health and rules across three scenes.
[`examples/nova-es/`](examples/nova-es/LEEME.md) is the same game in Spanish.

```bash
cargo run -p motor-studio -- examples/nova/title.dsl   # then "Play game"
```

## Demo game: Faro Astral

![Faro Astral, the 3D demo game](docs/assets/faro-astral.png)

**Faro Astral** ([`examples/faro_astral/`](examples/faro_astral/README.md), in Spanish) is a short 3D
game on floating islands: 9 fragments, rune switches, moving platforms and a lighthouse to light. It
shows `.glb` models, cameras that follow, stay still and take over for a moment, music and sounds.

```bash
cargo run -p motor-studio -- examples/faro_astral/title.dsl   # then "Play game"
```

---

## 3D Models

Scenes can show `.glb` (binary glTF 2.0) models: `e casa @box(2.2,1.5,1.2) at(0,0.75,0) mdl(casa.glb)`.
The model is only the look; the shape stays the physical body. Put your own models in the
scene's `assets/` folder (Studio's **Import…** button or drag and drop), or let the AI make
them with `make_model`.

`make_model` runs [Sculta](https://github.com/wrong-nebula/sculta), a small native 3D modeler,
as a separate process. Orbit Engine finds it in this order:

1. the `ORBIT_ENGINE_SCULTA` environment variable (full path to the binary);
2. a `sculta` (`sculta.exe` on Windows) binary next to the Orbit Engine executable;
3. `sculta` on the `PATH`.

Without Sculta, everything else works: the AI is told to build objects from shapes or to ask
for a `.glb`, and Studio's Agents tab says so. Sculta is GPL-3.0, so Orbit Engine never links
it, only runs it; shipping its binary inside an installer means shipping its license and
source too.

## Connecting AI Agents (MCP)

The installers include `motor-cli`:

| Installed with | Path of `motor-cli` |
| :--- | :--- |
| Windows installer | `%LOCALAPPDATA%\Programs\Orbit Engine\motor-cli.exe` |
| macOS `.dmg` | `/Applications/Orbit Engine Studio.app/Contents/MacOS/motor-cli` |
| `.deb` | `/usr/bin/motor-cli` |
| AppImage | the AppImage itself, with `cli mcp` instead of `mcp` |

From source, build it with `cargo build --release -p motor-cli`.

Register **Orbit Engine** with **Claude Code**:

```bash
claude mcp add orbit-engine -- /path/to/motor-cli mcp
```

Or add it to your project's `.mcp.json`:

```json
{
  "mcpServers": {
    "orbit-engine": {
      "command": "/path/to/motor-cli",
      "args": ["mcp"]
    }
  }
}
```

### Exposed MCP Tools

| Tool | Description |
| :--- | :--- |
| `load_scene(path)` / `save_scene(path)` | Load or serialize a `.dsl` scene file on disk |
| `get_dsl_slice(filter?)` | Read only the relevant entities/elements from the scene |
| `apply_patch(patch_str)` | Atomic multi-line patch (`scene` / `def` / `e` / `p` / `d` / `on`) — all or nothing |
| `simulate(ticks, dt?, inputs?, tries?)` | Deterministic headless play-test on a copy of the scene (no reload needed); `tries` runs several input scripts in one call; stops on win/lose; `save`/`load` use a fresh in-memory store |
| `probe_spatial()` / `get_entity(id)` | Low-token spatial state, AABB overlaps, bounds, and single-entity inspection |
| `get_feedback(dir?, clear?)` | Read human viewport pins (`pin_feedback.json`) and Intent Board (`intent.ir.txt`) |
| `list_assets(dir?)` | List PNG images (pixel size) and `.glb` models (meshes, size) inside the scene's `assets/` folder |
| `make_model(name, code?, preview?)` | Build a 3D model with [Sculta](#3d-models) and save it as `assets/<name>.glb`; compact text report, image only on request |
| `capture_frame(width?, height?, camera?, out_path?)` | On-demand offscreen render returning an inline PNG as MCP image content |

*Negotiates MCP protocol revisions `2025-11-25`, `2025-06-18`, `2025-03-26`, and `2024-11-05`.*

---

## Documentation

- **[Notes for AI Agents (`CLAUDE.md`)](CLAUDE.md)** — Architectural invariants, code style, and test rules
- **[Studio User Guide (`docs/studio.en.md`)](docs/studio.en.md)** — Complete walkthrough of Orbit Engine Studio ([en español](docs/studio.md))
- **[DSL v0.1 Specification (`docs/dsl-spec.md`)](docs/dsl-spec.md)** — Official scene language & atomic patch grammar
- **[Token Benchmark (`docs/token-benchmark.md`)](docs/token-benchmark.md)** — Measured payload & token ratios vs. JSON
- **[Contributing & Branch Workflow (`CONTRIBUTING.md`)](CONTRIBUTING.md)** — `feature/*` → `develop` → `stage` → `main`
- **[Installers and Releases (`packaging/README.md`)](packaging/README.md)** — How the Windows, macOS and Linux installers are built and published
- **[Cross-Platform CI (`.github/workflows/build.yml`)](.github/workflows/build.yml)** — Automated format, clippy, tests & Linux/Windows/macOS release builds

---

## License

Orbit Engine is open source under the [Apache License 2.0](LICENSE). The games you make with it are
entirely yours. Algorithms adapted from other projects keep their notices in [`LICENSES/`](LICENSES).

Found a bug or have an idea? [Open an issue](https://github.com/FrancisCuarto/orbit-engine/issues), in
English or Spanish. To send code, read [`CONTRIBUTING.md`](CONTRIBUTING.md).

---

<div align="center">
  <sub>Built with precision by <strong><a href="https://ivorbitgames.online">IV Orbit</a></strong> &middot; AI-First Engineering &middot; <a href="LICENSE">Apache-2.0</a></sub>
</div>
