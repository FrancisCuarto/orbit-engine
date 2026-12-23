# Nova — the Orbit Engine demo game

![Nova](../../docs/assets/nova-demo.png)

Nova is an astronaut who crashed on an unknown planet. To get home she has to recover the
**3 energy cores** that power the portal at the end of the level.

It is a complete 2D platformer made only with Orbit Engine scenes (no code): a title screen, a
long level with six areas and an ending. [`examples/nova-es`](../nova-es/LEEME.md) is the same
game in Spanish.

## Play

```bash
cargo run -p motor-studio -- examples/nova/title.dsl
```

Press **Play game** (or ▶ Play) and use:

| Key | Action |
| --- | --- |
| ← → or A D | Move |
| Space | Jump |

- You have **5 hearts**. Spikes, slimes and bats take one; falling into a pit takes one and puts
  you back at the last **beacon** you lit.
- **Stars** are points; **hearts** heal you.
- With the 3 cores the portal opens. Go through it and board the rocket.

To try it without a window (from the title screen into the level):

```bash
cargo run -p motor-cli -- run examples/nova/proyecto.orbit --ticks 300 --inputs "0-300:right"
```

## The level

1. **The crash**: Nova's ship, the controls and the goal.
2. **The hills**: steps, a spike pit and the first core on top of three platforms, guarded by a
   bat.
3. **The abyss**: a platform that moves forward and a lift over the void.
4. **The ruined cave**: torches, spikes, bats and the second core on a pile of crates.
5. **The climb**: platforms and a lift up to a plateau with the third core.
6. **The portal**: the last stretch; the sign reminds you that the portal needs the cores.

## What it shows of the engine

- **Shared elements** (`elements.dsl`): each thing in the game is defined once and the three
  scenes use copies of it.
- **Tiling** (`img(grass.png tile=2)`): ground of any length is a single entity.
- **Parallax** (`parallax=0.15`): sky, clouds, mountains, hills and forest at different speeds,
  and **depth** with the third coordinate of `at(x,y,z)`.
- **A camera that follows the player** within the limits of the level, and an **on-screen
  display** with hearts, stars and cores.
- **Animations**: Nova stands, walks or jumps depending on what she does, and blinks when hit.
- **Rules**: variables (`stars`, `cores` with a maximum of 3), health, checkpoints that change
  image, the portal that opens with `on var(cores>=3)`, and three scenes linked with `goto` and
  `proyecto.orbit` (stars and health carry over from one scene to the next).
- **Moving platforms** with `+patrol`, which carry Nova.

## Changing it

All the pixel art (16 pixels = 1 unit, a single palette) is drawn by `tools/draw_art.py`, which
needs Python 3 with Pillow. It always draws the same thing, so only what you edit changes.

```bash
python3 examples/nova/tools/draw_art.py   # the images of both languages
python3 examples/nova/tools/spanish.py    # after editing a scene: writes the ones in nova-es
```
