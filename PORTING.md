# Godot porting backlog

Godot reference: `third_party/godot/` (4.8-stable). Rules: `CLAUDE.md` → "Porting from Godot".
States: `[ ]` pending · `[x]` done · `[!]` blocked (with reason)
Format: `- [ ] <id> — <Godot paths> — deps: <comma-separated ids or —> — <notes>`
The agent takes the FIRST `[ ]` whose deps are all `[x]`. To reject a port, close its PR
without merging (the task is then skipped) or mark it `[!]` with the reason.
Each task lands as `crates/motor-core/src/algo/<id after the dot>.rs` + tests in
`crates/motor-core/tests/algo_tests.rs`. "Feeds" names the roadmap feature
(`docs/superpowers/specs/2026-12-18-godot-parity-roadmap.md`) that will wire it in.

Not ported: vectors, matrices, quaternions, rects (glam and `types.rs` already have them);
Node/SceneTree/Object/Variant/signals (the scene is the DSL `World`); physics and audio
servers (crates, F12/F2); Clipper-based polygon ops in `geometry_2d.cpp` (Boost licence).

## Math
- [x] math.funcs — core/math/math_funcs.h — deps: — — ease, smoothstep, move_toward, lerp_angle, angle_difference, inverse_lerp, remap, wrapf, snapped (only what glam lacks); tests: tests/core/math/test_math_funcs.cpp; also creates `algo/mod.rs` and `pub mod algo;`
- [x] math.interp — core/math/math_funcs.h — deps: math.funcs — cubic_interpolate(_in_time), cubic_interpolate_angle, bezier_interpolate, bezier_derivative; tests: test_math_funcs.cpp
- [x] math.easing — scene/animation/easing_equations.h — deps: — — Tween transition × ease types as one `ease(trans, ease, t)`; extra notice: LICENSES/penner-easing-LICENSE.txt; feeds F10
- [x] math.rng — core/math/random_pcg.h, core/math/random_pcg.cpp, thirdparty/misc/pcg.h — deps: — — seeded PCG32: randi, randf, randf_range, randi_range, randfn; extra notice: LICENSES/pcg-LICENSE.txt; tests: tests/core/math/test_random_number_generator.cpp; feeds roadmap 1.2 (seeded randomness)

## Geometry
- [x] geom.geometry2d — core/math/geometry_2d.h, core/math/geometry_2d.cpp — deps: math.funcs — segment intersection, closest points, point in polygon/triangle, polygon area/clockwise, segment–circle; no Clipper ops; tests: tests/core/math/test_geometry_2d.cpp
- [x] geom.triangulate — core/math/triangulate.h, core/math/triangulate.cpp — deps: geom.geometry2d — ear clipping for simple polygons; feeds F15/F16

## Navigation
- [x] nav.astar_grid — core/math/a_star_grid_2d.h, core/math/a_star_grid_2d.cpp — deps: math.funcs — solid cells, diagonal modes, heuristics, jumping off; deterministic tie-break; Godot has no tests for it: write them from its documented behaviour; feeds F15/F16
- [x] nav.astar — core/math/a_star.h, core/math/a_star.cpp — deps: — — AStar2D/3D point graph (ids, weights, enable/disable); tests: tests/core/math/test_astar.cpp; feeds F16

## Curves and colours
- [x] curve.curve — scene/resources/curve.h, scene/resources/curve.cpp — deps: math.interp — `Curve` only (points, tangents, sample, bake/sample_baked); tests: tests/scene/test_curve.cpp; feeds F10/F14
- [x] curve.gradient — scene/resources/gradient.h, scene/resources/gradient.cpp — deps: math.interp — offsets + colours, linear/constant/cubic sample; tests: tests/scene/test_gradient.cpp; feeds F14
- [x] curve.curve2d — scene/resources/curve.h, scene/resources/curve.cpp — deps: curve.curve — `Curve2D` Bézier path: bake, sample_baked, closest offset/point; tests: tests/scene/test_curve_2d.cpp; feeds F10/F16

## Camera
- [x] camera.camera2d — scene/2d/camera_2d.h, scene/2d/camera_2d.cpp — deps: math.funcs — pure `update(state, target, dt) -> state`: position smoothing, limits (+ limit smoothing), drag margins, zoom; cosmetic, outside the sim; tests: tests/scene/test_camera_2d.cpp; feeds F6

## Input
- [ ] input.axis — core/input/input.cpp, core/input/input_map.cpp — deps: — — action strength with deadzone, get_axis, get_vector (circular deadzone, clamp to unit length); feeds F7

## In-game UI layout
- [ ] ui.anchors — scene/gui/control.h, scene/gui/control.cpp — deps: — — anchors + offsets → rect, layout presets, min-size grow direction; only that math; tests: tests/scene/test_control.cpp; feeds F5/F26
- [ ] ui.box — scene/gui/box_container.h, scene/gui/box_container.cpp — deps: — — `_resort`: min sizes, stretch ratios, separation, alignment; tests: tests/scene/test_box_container.cpp; feeds F5
- [ ] ui.flow — scene/gui/flow_container.h, scene/gui/flow_container.cpp — deps: ui.box — wrapping rows/columns; feeds F5

## 2D backgrounds
- [ ] parallax.parallax2d — scene/2d/parallax_2d.h, scene/2d/parallax_2d.cpp — deps: — — scroll scale/offset, autoscroll, repeat size/times, screen offset; tests: tests/scene/test_parallax_2d.cpp; feeds F28
