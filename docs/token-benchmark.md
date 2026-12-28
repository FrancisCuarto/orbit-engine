# Token Benchmark: Orbit Engine DSL vs. JSON

Measured with `cargo run -p motor-core --example token_bench` on a synthetic level of
platforms, coins and a player (see [the example](../crates/motor-core/examples/token_bench.rs)).

**Methodology & caveats**
- Sizes are **measured bytes**. Token counts are **estimates** (~4 bytes/token); real BPE counts
  vary by model. For exact figures, send the printed payloads to your model's token-counting API.
- "JSON" is `serde_json` of the in-memory `World`, which includes runtime fields (velocity,
  patrol progress, …). A hand-written JSON scene would be smaller, so treat the ratio as an
  upper bound. A tight hand-written JSON format usually lands around 4–6× the DSL.

## 1. Full scene

| Entities | DSL | JSON compact | JSON pretty | pretty / DSL | `probe_spatial` |
| ---: | ---: | ---: | ---: | ---: | ---: |
| 4 | 312 B (~78 tok) | 1,752 B (~438 tok) | 4,070 B (~1,018 tok) | 13.0× | 133 B (~34 tok) |
| 100 | 6,830 B (~1.7k tok) | 37,862 B (~9.5k tok) | 91,380 B (~23k tok) | 13.4× | 2,199 B (~550 tok) |
| 1000 | 70,525 B (~17.6k tok) | 379,955 B (~95k tok) | 913,473 B (~228k tok) | 13.0× | 23,496 B (~5.9k tok) |

The DSL ratio stays constant as scenes grow; the absolute cost does not. On big scenes,
read only what you need with `get_dsl_slice(filter)` and `get_entity(id)`.

## 2. Incremental change

`p plat0 v=4 at(4,2,0)` is **21 bytes**. Rewriting the 100-entity scene as pretty JSON is
91,380 bytes (~4,350× larger). Patches are atomic: a failing line leaves the world untouched.

## 3. Checking the result

- `probe_spatial` grows linearly (~6 tokens/entity) because it lists every position.
  `get_entity(id)` costs ~20–30 tokens.
- `simulate(ticks, inputs)` returns one deduplicated line, e.g.
  `status=won events(123): gameover(won), goal(player->goal), …`, so the agent can play-test
  a level without screenshots.
- `capture_frame` returns an inline PNG. Image tokens scale with resolution
  (~width×height/750 for Claude), so a 320×240 frame is ~100 tokens and 1280×720 is ~1,200.
  Use it only when spatial text isn't enough.

## 4. Game logic (variables, health and rules)

Measured when the game logic was added (same ~4 bytes/token estimate):

| What | Before | After |
| --- | ---: | ---: |
| Scene without `var`, `+hp` or new rules | unchanged | unchanged (byte for byte) |
| `apply_patch` tool description (sent every turn, cached) | 1,073 B (~270 tok) | 1,566 B (~390 tok) |
| `docs/dsl-spec.md` (in the Studio assistant's system prompt, cached) | 9,044 B (~2.3k tok) | 13,062 B (~3.3k tok) |

A whole mechanic is one line: `on touch(:heroe :moneda) -> destroy(other), add(monedas 1)`
is 59 bytes (~15 tokens). `simulate` lists rule effects, not every contact: touches are left
out and each variable shows only its last value, e.g.
`destroyed(moneda1), hurt(jugador 2/3), spawned(moneda_1), var(monedas=3)`.

## 5. Cameras (`cam`)

Measured when `cam` lines were added (same ~4 bytes/token estimate):

| What | Before | After |
| --- | ---: | ---: |
| Scene without `cam` | unchanged | unchanged (byte for byte) |
| `apply_patch` tool description (sent every turn, cached) | 2,553 B (~638 tok) | 2,800 B (~700 tok) |
| `docs/dsl-spec.md` (in the Studio assistant's system prompt, cached) | 26,921 B (~6.7k tok) | 29,598 B (~7.4k tok) |

A default follow camera is `cam a follow=h` (**14 bytes**, ~4 tokens); a typical 3D
third-person camera (`cam principal follow=jugador dist=9 pitch=-25`) is **43 bytes** (~11
tokens). `inspect_world_summary` only adds ` cams:...` when the scene declares cameras.

## 6. Sounds (`music`, `sound(...)`, `sfx(...)`)

Measured when sounds were added (same ~4 bytes/token estimate):

| What | Before | After |
| --- | ---: | ---: |
| Scene without sounds | unchanged | unchanged (byte for byte) |
| `apply_patch` tool description (sent every turn, cached) | 2,897 B (~724 tok) | 3,164 B (~791 tok) |
| `docs/dsl-spec.md` (in the Studio assistant's system prompt, cached) | 30,700 B (~7.7k tok) | 32,532 B (~8.1k tok) |

Scene music is ` music=tema.ogg vol=0.6` on the `scene` line (**23 bytes**, ~6 tokens).
A hero with the three automatic sounds adds `sfx(jump=a.wav land=b.wav hurt=c.wav)` (**41 bytes**, ~10 tokens).

## 7. Interface (`ui`)

Measured when the in-game interface (`ui`, `restart`, `quit`, `click`) was added (same ~4 bytes/token estimate):

| What | Before | After |
| --- | ---: | ---: |
| Scene without `ui` | unchanged | unchanged (byte for byte) |
| `apply_patch` tool description (sent every turn, cached) | 3,231 B (~808 tok) | 3,639 B (~910 tok) |
| `docs/dsl-spec.md` (in the Studio assistant's system prompt, cached) | 33,598 B (~8.4k tok) | 39,018 B (~9.7k tok) |

A health bar is `ui vida bar(hp) top-right` (**25 bytes**, ~6 tokens), and a Play button is
`ui jugar button(Jugar) -> goto(nivel1)` (**38 bytes**, ~10 tokens). `inspect_world_summary`
only adds ` ui:...` and ` buttons:...` when the current screen declares interface items.
