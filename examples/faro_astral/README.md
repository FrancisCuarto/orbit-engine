# Faro Astral

A short 3D game on floating islands, in Spanish: jump, collect the 9 fragments, open the gates with
the rune switches and light the lighthouse. It shows 3D models (`mdl`), cameras that follow the
player, stay still or take over for a moment (`cam`, `camera`, `shake`), music and sounds, moving
platforms, hazards, health and a game of four scenes.

```bash
cargo run -p motor-studio -- examples/faro_astral/title.dsl   # then "Play game"
```

- **WASD / arrows**: move, as the camera sees it
- **Space**: jump
- **E**: use a rune switch or the altar
- **Drag with the right button**: turn the camera

## Where its art and sounds come from

Everything in `assets/` was made for this game by the scripts in `tools/` and has the licence of the
engine. Nothing was downloaded. The lettering of the two signs uses the fonts Noto Serif, Noto Sans
(SIL Open Font License) and DejaVu Sans.

| Files | Made by |
| --- | --- |
| `title_banner.png`, `summit_plaque.png` | `gen_banners_and_decals.py` (Python, NumPy, Pillow) |
| `*.glb` | `gen_models_batch1.py` and `gen_models_batch2.py` (Blender 5.3), then `shrink_models.py` |
| `bgm_*.ogg`, `sfx_*.wav` | `gen_audio.py` (Python, NumPy, FFmpeg) |

To make them again, from this folder:

```bash
python3 tools/gen_banners_and_decals.py   # first: the models use its pictures
blender -b --factory-startup --python tools/gen_models_batch1.py
blender -b --factory-startup --python tools/gen_models_batch2.py
python3 tools/shrink_models.py
python3 tools/gen_audio.py
```
