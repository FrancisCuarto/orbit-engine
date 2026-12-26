import math
import os
import random
import sys
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))

import bpy
import bmesh
from mathutils import Vector

from lib_orbit_blender import (
    reset_scene,
    make_palette,
    make_decal_mat,
    add_box,
    add_cyl,
    add_sphere,
    add_torus,
    add_crystal,
    add_spike_crystal,
    add_gear,
    set_planar_uv,
    finalize_bake_and_export,
)


def build_portal_arch():
    """Celestial stone & gold arch with solar emblem and cyan-violet starlight vortex disc, @box(2.2, 2.6, 0.8)."""
    reset_scene()
    P = make_palette(z_min=-1.3, z_max=1.3)
    vortex_mat = make_decal_mat("VortexDecal", "portal_vortex_decal.png", ao_color="#121836", ao_strength=0.10, boost=1.12)
    objs = []

    # Stepped base threshold slab spanning width 2.2, depth 0.8
    objs.append(add_box("base_step1", (2.20, 0.80, 0.16), loc=(0, 0, -1.22), mat=P["stone_dark"], bevel=0.02))
    objs.append(add_box("base_step2", (2.00, 0.68, 0.10), loc=(0, 0, -1.09), mat=P["limestone"], bevel=0.015))
    objs.append(add_box("base_rune_line", (1.42, 0.18, 0.03), loc=(0, 0, -1.03), mat=P["glow_cyan"], bevel=0.006))

    # Twin carved stone & bronze columns (x = -0.82, +0.82)
    for sx in (-1, 1):
        cx = sx * 0.82
        objs.append(add_box(f"col_plinth_{sx}", (0.48, 0.56, 0.22), loc=(cx, 0, -0.94), mat=P["bronze"], bevel=0.02))
        objs.append(add_cyl(f"col_shaft_{sx}", 0.21, 0.19, 1.12, verts=12, loc=(cx, 0, -0.28), mat=P["limestone"]))
        # Golden ring accents on shafts
        for rz in (-0.64, -0.28, 0.08):
            objs.append(add_torus(f"col_ring_{sx}_{rz}", 0.215, 0.026, loc=(cx, 0, rz), mat=P["gold"]))
        objs.append(add_box(f"col_cap_{sx}", (0.48, 0.54, 0.16), loc=(cx, 0, 0.34), mat=P["bronze"], bevel=0.02))

    # Semicircular segmented stone & gold archway (center at z = 0.34, radius = 0.82)
    arch_cz = 0.34
    arch_r = 0.82
    n_voussoirs = 13
    for i in range(n_voussoirs):
        t = i / (n_voussoirs - 1)
        ang = t * math.pi  # 0 (right) -> pi (left)
        vx = arch_r * math.cos(ang)
        vz = arch_cz + arch_r * math.sin(ang)
        is_key = (i == n_voussoirs // 2)
        bw = 0.26 if is_key else 0.22
        bh = 0.34 if is_key else 0.26
        bd = 0.50 if is_key else 0.44
        m = P["gold"] if is_key else (P["limestone"] if i % 2 == 0 else P["stone_dark"])
        objs.append(add_box(
            f"voussoir_{i}", (bw, bd, bh),
            loc=(vx, 0, vz), rot=(0, -(ang - math.pi * 0.5), 0), mat=m, bevel=0.018,
        ))
    # Inner & outer golden arch trim arcs (composed of smooth segments)
    for r_arc, thick, m_arc in [(0.68, 0.032, P["glow_cyan"]), (0.97, 0.038, P["gold"])]:
        for i in range(18):
            ang = (i + 0.5) * math.pi / 18.0
            ax = r_arc * math.cos(ang)
            az = arch_cz + r_arc * math.sin(ang)
            objs.append(add_box(
                f"arc_{r_arc}_{i}", (0.19, 0.46 if r_arc > 0.8 else 0.22, thick * 2),
                loc=(ax, 0, az), rot=(0, -(ang - math.pi * 0.5), 0), mat=m_arc, bevel=0.008,
            ))

    # Bold radiant golden solar emblem at top crown (reaching z = +1.36)
    sun_z = 1.26
    objs.append(add_torus("sun_ring", 0.21, 0.034, loc=(0, 0, sun_z), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    objs.append(add_sphere("sun_core", 0.13, segs=18, rings=12, loc=(0, 0, sun_z), scale=(1.0, 0.55, 1.0), mat=P["glow_gold"]))
    for i in range(8):
        a = i * math.tau / 8.0
        r_len = 0.28 if i % 2 == 0 else 0.19
        rx = (0.20 + r_len * 0.35) * math.cos(a)
        rz = sun_z + (0.20 + r_len * 0.35) * math.sin(a)
        objs.append(add_crystal(f"sun_ray_{i}", 0.042, r_len, sides=4, loc=(rx, 0, rz), rot=(0, -(a - math.pi * 0.5), 0), mat=P["glow_gold"]))

    # Single continuous arched astral vortex slab (ZERO double-circle seam!)
    bm = bmesh.new()
    arch_r_in = 0.66
    z_bot_v = -1.03
    z_arc_c = 0.34
    hy = 0.036
    # Perimeter profile: bottom-left -> bottom-right -> semicircle arc back to top-left
    prof = [(-arch_r_in, z_bot_v), (arch_r_in, z_bot_v)]
    for i in range(19):
        a = i * math.pi / 18.0
        prof.append((arch_r_in * math.cos(a), z_arc_c + arch_r_in * math.sin(a)))
    front_v = [bm.verts.new((x, -hy, z)) for (x, z) in prof]
    back_v = [bm.verts.new((x, hy, z)) for (x, z) in prof]
    fc = bm.verts.new((0.0, -hy, -0.04))
    bc = bm.verts.new((0.0, hy, -0.04))
    nv = len(prof)
    for i in range(nv):
        j = (i + 1) % nv
        bm.faces.new((front_v[i], front_v[j], fc))
        bm.faces.new((back_v[j], back_v[i], bc))
        bm.faces.new((front_v[i], back_v[i], back_v[j], front_v[j]))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    vmesh = bpy.data.meshes.new("vortex_panel")
    bm.to_mesh(vmesh)
    bm.free()
    vortex_obj = bpy.data.objects.new("vortex_panel", vmesh)
    bpy.context.collection.objects.link(vortex_obj)
    vortex_obj.data.materials.append(vortex_mat)
    for poly in vortex_obj.data.polygons:
        poly.use_smooth = True
    set_planar_uv(vortex_obj, "UVDecal", axis="Y", bounds=(-0.70, 0.70, -1.03, 1.00))
    objs.append(vortex_obj)

    finalize_bake_and_export(objs, "portal_arch.glb", target_size=(2.20, 0.80, 2.60), tex_size=1024, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def build_sentinel_drone():
    """Hostile mechanical sentinel: dark obsidian sphere, bronze armor plates, spiked equatorial gear ring, glowing red optical lens, @sphere(0.55)."""
    reset_scene()
    P = make_palette(z_min=-0.55, z_max=0.55)
    objs = []

    # Dark obsidian armored core sphere
    objs.append(add_sphere("core_sphere", 0.36, segs=28, rings=18, loc=(0, 0, 0), mat=P["obsidian"]))
    # Bronze polar armor caps & meridian ribs
    objs.append(add_sphere("top_cap", 0.375, segs=24, rings=12, loc=(0, 0, 0.14), scale=(0.82, 0.82, 0.65), mat=P["bronze"]))
    objs.append(add_sphere("bot_cap", 0.375, segs=24, rings=12, loc=(0, 0, -0.14), scale=(0.82, 0.82, 0.65), mat=P["bronze"]))
    objs.append(add_cyl("top_spire", 0.08, 0.015, 0.22, verts=8, loc=(0, 0, 0.44), mat=P["gold"]))
    objs.append(add_cyl("bot_spire", 0.08, 0.015, 0.22, verts=8, loc=(0, 0, -0.44), rot=(math.pi, 0, 0), mat=P["gold"]))

    # Bronze armor meridian bands
    objs.append(add_torus("meridian_1", 0.37, 0.024, loc=(0, 0, 0), rot=(0, math.pi / 2, 0), mat=P["bronze"]))
    objs.append(add_torus("meridian_2", 0.37, 0.024, loc=(0, 0, 0), rot=(math.pi / 2, 0, 0), mat=P["bronze"]))

    # Toothed equatorial gear ring + 8 menacing spikes spanning full diameter 1.10
    objs.append(add_gear("eq_gear", 0.46, 0.38, 0.075, teeth=16, loc=(0, 0, 0), mat=P["bronze"]))
    objs.append(add_torus("eq_trim", 0.40, 0.022, loc=(0, 0, 0.045), mat=P["gold"]))
    objs.append(add_torus("eq_trim_b", 0.40, 0.022, loc=(0, 0, -0.045), mat=P["gold"]))

    for i in range(8):
        a = i * math.tau / 8.0 + math.pi / 8.0
        # Leave small gap right in front of the optical eye if too close, or offset by pi/8 so eye sits cleanly between 2 spikes!
        sx, sy = 0.46 * math.cos(a), 0.46 * math.sin(a)
        objs.append(add_cyl(
            f"spike_{i}", 0.052, 0.006, 0.18, verts=6,
            loc=(sx, sy, 0), rot=(0, math.pi / 2, a), mat=P["obsidian"], smooth=False,
        ))
        objs.append(add_torus(
            f"spike_collar_{i}", 0.050, 0.012, major_segs=12, minor_segs=8,
            loc=(0.41 * math.cos(a), 0.41 * math.sin(a), 0), rot=(0, math.pi / 2, a), mat=P["gold"],
        ))

    # Menacing glowing crimson optical eye facing front (-Y -> glTF +Z)
    objs.append(add_cyl("eye_housing", 0.175, 0.155, 0.12, verts=24, loc=(0, -0.34, 0.02), rot=(math.pi / 2, 0, 0), mat=P["bronze"]))
    objs.append(add_torus("eye_bezel", 0.158, 0.026, loc=(0, -0.39, 0.02), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    objs.append(add_sphere("eye_lens", 0.132, segs=22, rings=14, loc=(0, -0.395, 0.02), scale=(1.0, 0.48, 1.0), mat=P["glow_crimson"]))
    # Hot bright pupil core
    objs.append(add_sphere("eye_pupil", 0.058, segs=16, rings=10, loc=(0, -0.452, 0.02), scale=(1.0, 0.35, 1.0), mat=P["glow_gold"]))
    # Angled menacing brow hood over eye
    objs.append(add_box("eye_brow", (0.30, 0.14, 0.045), loc=(0, -0.37, 0.16), rot=(-0.22, 0, 0), mat=P["obsidian"], bevel=0.01))

    # Rear thruster vent (+Y)
    objs.append(add_cyl("rear_vent", 0.12, 0.10, 0.08, verts=16, loc=(0, 0.35, 0), rot=(math.pi / 2, 0, 0), mat=P["bronze"]))
    objs.append(add_sphere("rear_glow", 0.075, segs=14, rings=10, loc=(0, 0.385, 0), scale=(1, 0.4, 1), mat=P["glow_crimson"]))

    finalize_bake_and_export(objs, "sentinel_drone.glb", target_size=(1.10, 1.10, 1.10), tex_size=1024, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def build_void_spikes():
    """Dark riveted metal grating with clusters of razor-sharp crimson/violet void crystals, @box(1.8, 0.5, 1.8)."""
    reset_scene()
    P = make_palette(z_min=-0.25, z_max=0.25)
    objs = []

    w, d, h = 1.80, 1.80, 0.50
    # Dark obsidian/iron outer base frame covering exact 1.8 x 1.8
    objs.append(add_box("grate_base", (w, d, 0.11), loc=(0, 0, -0.195), mat=P["obsidian"], bevel=0.018))
    # Glowing void under-rift seam inside grate
    objs.append(add_box("void_glow_plate", (w * 0.86, d * 0.86, 0.04), loc=(0, 0, -0.135), mat=P["glow_void"]))
    # Criss-cross iron grating bars over glowing void rift
    for i in range(-2, 3):
        off = i * 0.32
        objs.append(add_box(f"bar_x_{i}", (w * 0.94, 0.06, 0.055), loc=(0, off, -0.12), mat=P["obsidian"], bevel=0.008))
        objs.append(add_box(f"bar_y_{i}", (0.06, d * 0.94, 0.055), loc=(off, 0, -0.12), mat=P["obsidian"], bevel=0.008))
    # Bronze corner plates & rivets
    for sx in (-1, 1):
        for sy in (-1, 1):
            objs.append(add_box(f"corner_{sx}_{sy}", (0.24, 0.24, 0.13), loc=(sx * 0.78, sy * 0.78, -0.185), mat=P["bronze"], bevel=0.015))
            objs.append(add_sphere(f"rivet_{sx}_{sy}", 0.038, segs=10, rings=8, loc=(sx * 0.78, sy * 0.78, -0.11), mat=P["gold"]))

    # Dense dramatic clusters of sharp crimson/violet crystal spikes bursting upward to z = +0.25
    rng = random.Random(77)
    clusters = [
        (0.0, 0.0, 0.39, 0.14),
        (-0.48, -0.42, 0.36, 0.12),
        (0.50, -0.38, 0.35, 0.12),
        (-0.45, 0.46, 0.37, 0.12),
        (0.46, 0.44, 0.36, 0.12),
        (0.02, -0.56, 0.30, 0.10),
        (-0.58, 0.04, 0.31, 0.10),
        (0.58, -0.02, 0.30, 0.10),
        (-0.04, 0.56, 0.32, 0.10),
    ]
    for ci, (cx, cy, ch, cr) in enumerate(clusters):
        # Main central crystal of cluster
        mat_c = P["glow_crimson"] if ci % 2 == 0 else P["glow_void"]
        objs.append(add_spike_crystal(
            f"sp_main_{ci}", cr, ch, sides=5,
            loc=(cx, cy, -0.13),
            rot=(rng.uniform(-0.18, 0.18), rng.uniform(-0.18, 0.18), rng.uniform(0, math.tau)),
            mat=mat_c,
        ))
        # 2 angled satellite shards around each cluster
        for s_idx in range(2):
            sa = rng.uniform(0, math.tau)
            dist = cr * 0.75
            objs.append(add_spike_crystal(
                f"sp_sub_{ci}_{s_idx}", cr * 0.62, ch * 0.68, sides=5,
                loc=(cx + dist * math.cos(sa), cy + dist * math.sin(sa), -0.13),
                rot=(0.32 * math.sin(sa), -0.32 * math.cos(sa), sa),
                mat=P["glow_void"] if s_idx == 0 else P["glow_crimson"],
            ))

    finalize_bake_and_export(objs, "void_spikes.glb", target_size=(w, d, h), tex_size=1024, fit_mode="exact", split_angle_deg=35.0, samples=16)


def build_heart_cell():
    """Healing emerald crystal capsule wrapped in delicate golden filigree, @sphere(0.4)."""
    reset_scene()
    P = make_palette(z_min=-0.40, z_max=0.40)
    objs = []

    # Luminous faceted emerald crystal core
    objs.append(add_crystal("emerald_core", 0.25, 0.58, sides=8, loc=(0, 0, 0), mat=P["glow_emerald"]))
    # Golden filigree equatorial ring + 2 crossed vertical meridian cages
    objs.append(add_torus("fil_eq", 0.295, 0.024, major_segs=32, minor_segs=10, loc=(0, 0, 0), mat=P["gold"]))
    objs.append(add_torus("fil_m1", 0.305, 0.020, major_segs=32, minor_segs=10, loc=(0, 0, 0), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    objs.append(add_torus("fil_m2", 0.305, 0.020, major_segs=32, minor_segs=10, loc=(0, 0, 0), rot=(math.pi / 2, 0, math.pi / 2), mat=P["gold"]))
    # Ornamental top & bottom bronze/gold capsule finials reaching +-0.40
    objs.append(add_cyl("cap_top", 0.13, 0.06, 0.10, verts=8, loc=(0, 0, 0.31), mat=P["bronze"], smooth=False))
    objs.append(add_sphere("finial_top", 0.055, segs=12, rings=8, loc=(0, 0, 0.37), mat=P["gold"]))
    objs.append(add_cyl("cap_bot", 0.06, 0.13, 0.10, verts=8, loc=(0, 0, -0.31), mat=P["bronze"], smooth=False))
    objs.append(add_sphere("finial_bot", 0.055, segs=12, rings=8, loc=(0, 0, -0.37), mat=P["gold"]))
    # 4 equatorial golden gem studs
    for i in range(4):
        a = i * math.pi * 0.5 + math.pi * 0.25
        objs.append(add_sphere(f"stud_{i}", 0.042, segs=12, rings=8, loc=(0.315 * math.cos(a), 0.315 * math.sin(a), 0), mat=P["glow_gold"]))

    finalize_bake_and_export(objs, "heart_cell.glb", target_size=(0.80, 0.80, 0.80), tex_size=512, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def _build_lighthouse(filename, lit=False):
    """Grand Astral Lighthouse tower (dormant or lit), @box(2.8, 5.2, 2.8)."""
    reset_scene()
    P = make_palette(z_min=-2.6, z_max=2.6)
    objs = []

    win_mat = P["glow_gold"] if lit else P["obsidian"]
    core_mat = P["glow_gold"] if lit else P["dark_crystal"]
    accent_mat = P["glow_cyan"] if lit else P["bronze"]
    ring_mat = P["glow_gold"] if lit else P["gold"]

    # 1. Monumental Stepped Octagonal Stone Base (z = -2.60 .. -1.45, width 2.8)
    objs.append(add_cyl("base_tier1", 1.48, 1.40, 0.32, verts=8, loc=(0, 0, -2.44), rot=(0, 0, math.pi / 8), mat=P["stone_dark"], smooth=False))
    objs.append(add_cyl("base_tier2", 1.32, 1.18, 0.54, verts=8, loc=(0, 0, -2.01), rot=(0, 0, math.pi / 8), mat=P["limestone"], smooth=False))
    objs.append(add_cyl("base_cornice", 1.24, 1.12, 0.18, verts=8, loc=(0, 0, -1.65), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))

    # 8 radial stone buttresses around base
    for i in range(8):
        a = i * math.tau / 8.0
        bx, by = 1.18 * math.cos(a), 1.18 * math.sin(a)
        objs.append(add_box(f"buttress_{i}", (0.34, 0.24, 0.72), loc=(bx, by, -2.06), rot=(0, 0, a), mat=P["stone_dark"], bevel=0.02))

    # Monumental front bronze doorway facing -Y (glTF +Z)
    objs.append(add_box("door_frame", (0.76, 0.28, 0.92), loc=(0, -1.16, -2.04), mat=P["bronze"], bevel=0.02))
    objs.append(add_box("door_panel", (0.52, 0.16, 0.76), loc=(0, -1.24, -2.08), mat=P["glow_cyan"] if lit else P["obsidian"], bevel=0.01))
    objs.append(add_torus("door_arch", 0.30, 0.055, loc=(0, -1.24, -1.66), rot=(math.pi / 2, 0, 0), mat=ring_mat))

    # 2. Tapered Octagonal Stone Tower Shaft (z = -1.56 .. +0.96)
    objs.append(add_cyl("tower_shaft", 1.04, 0.76, 2.52, verts=8, loc=(0, 0, -0.30), rot=(0, 0, math.pi / 8), mat=P["limestone"], smooth=False))

    # Continuous carved spiral relief ribbon hugging the octagonal tower shaft
    n_spiral = 72
    for i in range(n_spiral):
        t = i / (n_spiral - 1)
        ang = t * math.tau * 1.75 - math.pi * 0.5
        sz = -1.44 + t * 2.30
        rad = (0.97 * (1.0 - t) + 0.72 * t)
        objs.append(add_box(
            f"spiral_seg_{i}", (0.24, 0.13, 0.085),
            loc=(rad * math.cos(ang), rad * math.sin(ang), sz),
            rot=(0.15, 0, ang + math.pi * 0.5),
            mat=P["bronze"],
            bevel=0.008,
        ))
        if i % 3 == 0:
            objs.append(add_sphere(
                f"spiral_gem_{i}", 0.042, segs=10, rings=8,
                loc=((rad + 0.055) * math.cos(ang), (rad + 0.055) * math.sin(ang), sz),
                mat=P["glow_cyan"] if lit else P["gold"],
            ))

    # Illuminated (or dark) tall observatory windows on 4 cardinal sides at two heights
    for wz, wr in [(-0.78, 0.93), (0.28, 0.82)]:
        for i in range(4):
            a = i * math.pi * 0.5
            wx, wy = wr * math.cos(a), wr * math.sin(a)
            objs.append(add_box(f"win_frame_{wz}_{i}", (0.34, 0.16, 0.50), loc=(wx, wy, wz), rot=(0, 0, a + math.pi * 0.5), mat=P["bronze"], bevel=0.015))
            objs.append(add_box(f"win_glass_{wz}_{i}", (0.22, 0.19, 0.38), loc=(wx * 1.02, wy * 1.02, wz), rot=(0, 0, a + math.pi * 0.5), mat=win_mat, bevel=0.008))

    # 3. Corbeled Bronze Balcony (z = +0.96 .. +1.34)
    objs.append(add_cyl("balcony_corbel", 0.78, 1.14, 0.24, verts=8, loc=(0, 0, 1.04), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))
    objs.append(add_cyl("balcony_deck", 1.18, 1.18, 0.10, verts=16, loc=(0, 0, 1.20), mat=P["gold"] if lit else P["stone_dark"]))
    objs.append(add_torus("balcony_rail_top", 1.12, 0.036, major_segs=32, minor_segs=10, loc=(0, 0, 1.46), mat=ring_mat))
    objs.append(add_torus("balcony_rail_mid", 1.12, 0.022, major_segs=32, minor_segs=10, loc=(0, 0, 1.34), mat=P["bronze"]))
    for i in range(8):
        a = i * math.tau / 8.0
        px, py = 1.12 * math.cos(a), 1.12 * math.sin(a)
        objs.append(add_cyl(f"rail_post_{i}", 0.036, 0.036, 0.28, verts=8, loc=(px, py, 1.34), mat=P["bronze"]))
        objs.append(add_sphere(f"rail_orb_{i}", 0.052, segs=10, rings=8, loc=(px, py, 1.49), mat=P["glow_cyan"] if lit else P["gold"]))

    # 4. Crystal Lantern Chamber (z = +1.25 .. +2.02)
    # Inner beacon crystal core (dark dormant indigo when off, blazing gold+cyan sun crystal when lit!)
    if lit:
        objs.append(add_crystal("beacon_core", 0.46, 0.84, sides=8, loc=(0, 0, 1.64), mat=P["glow_gold"]))
        objs.append(add_torus("beacon_halo_1", 0.56, 0.038, loc=(0, 0, 1.64), rot=(math.radians(24), 0, 0), mat=P["glow_cyan"]))
        objs.append(add_torus("beacon_halo_2", 0.56, 0.038, loc=(0, 0, 1.64), rot=(math.radians(-24), 0, math.pi / 2), mat=P["glow_gold"]))
    else:
        objs.append(add_crystal("beacon_core", 0.38, 0.68, sides=8, loc=(0, 0, 1.64), mat=core_mat))

    # 8 bronze lantern chamber mullions around the crystal
    for i in range(8):
        a = i * math.tau / 8.0 + math.pi / 8.0
        mx, my = 0.74 * math.cos(a), 0.74 * math.sin(a)
        objs.append(add_cyl(f"mullion_{i}", 0.048, 0.042, 0.78, verts=8, loc=(mx, my, 1.64), mat=P["bronze"]))
    objs.append(add_torus("chamber_top_ring", 0.78, 0.055, loc=(0, 0, 2.02), mat=ring_mat))

    # 5. Domed Bronze Roof & Astrolabe Spire reaching +2.60
    objs.append(add_cyl("roof_dome", 0.82, 0.24, 0.30, verts=16, loc=(0, 0, 2.18), mat=P["bronze"]))
    objs.append(add_cyl("spire_rod", 0.06, 0.02, 0.42, verts=12, loc=(0, 0, 2.42), mat=ring_mat))
    # Crossed golden astrolabe rings crowning the lighthouse
    objs.append(add_torus("crown_astro_1", 0.30, 0.026, loc=(0, 0, 2.40), rot=(math.radians(65), math.radians(15), 0), mat=ring_mat))
    objs.append(add_torus("crown_astro_2", 0.25, 0.022, loc=(0, 0, 2.40), rot=(math.radians(-60), math.radians(40), math.pi / 3), mat=P["glow_cyan"] if lit else P["bronze"]))
    objs.append(add_crystal("spire_star", 0.085, 0.22, sides=4, loc=(0, 0, 2.60), mat=P["glow_gold"] if lit else P["gold"]))

    finalize_bake_and_export(objs, filename, target_size=(2.80, 2.80, 5.20), tex_size=1024, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def build_ruin_pillar():
    """Tall architectural carved stone column with bronze capital and star engravings, @box(0.8, 2.4, 0.8)."""
    reset_scene()
    P = make_palette(z_min=-1.2, z_max=1.2)
    objs = []

    # Stepped base plinth (width 0.80)
    objs.append(add_box("plinth_bot", (0.80, 0.80, 0.18), loc=(0, 0, -1.11), mat=P["stone_dark"], bevel=0.02))
    objs.append(add_box("plinth_mid", (0.68, 0.68, 0.14), loc=(0, 0, -0.95), mat=P["limestone"], bevel=0.02))
    objs.append(add_torus("base_collar", 0.31, 0.042, loc=(0, 0, -0.84), mat=P["bronze"]))

    # Fluted stone column shaft (12-sided fluted look via 12 vertical stone ribs + inner core)
    objs.append(add_cyl("shaft_core", 0.28, 0.25, 1.68, verts=16, loc=(0, 0, 0.0), mat=P["limestone"]))
    for i in range(8):
        a = i * math.tau / 8.0
        objs.append(add_cyl(f"flute_rib_{i}", 0.055, 0.048, 1.56, verts=8, loc=(0.255 * math.cos(a), 0.255 * math.sin(a), 0.0), mat=P["limestone"]))

    # Engraved celestial golden ring bands & star medallions along shaft
    for rz in (-0.42, 0.06, 0.52):
        objs.append(add_torus(f"gold_band_{rz}", 0.295, 0.024, loc=(0, 0, rz), mat=P["gold"]))
    for i in range(4):
        a = i * math.pi * 0.5
        objs.append(add_crystal(f"star_inlay_{i}", 0.055, 0.14, sides=4, loc=(0.295 * math.cos(a), 0.295 * math.sin(a), 0.06), mat=P["glow_cyan"]))

    # Ornate bronze-and-gold capital at top (+0.82 .. +1.20)
    objs.append(add_torus("cap_neck", 0.29, 0.036, loc=(0, 0, 0.82), mat=P["gold"]))
    objs.append(add_cyl("cap_bell", 0.26, 0.38, 0.22, verts=8, loc=(0, 0, 0.96), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))
    objs.append(add_box("cap_abacus", (0.80, 0.80, 0.14), loc=(0, 0, 1.13), mat=P["bronze"], bevel=0.022))
    # Corner gilded volutes
    for sx in (-1, 1):
        for sy in (-1, 1):
            objs.append(add_sphere(f"volute_{sx}_{sy}", 0.075, segs=12, rings=8, loc=(sx * 0.34, sy * 0.34, 1.03), mat=P["gold"]))

    finalize_bake_and_export(objs, "ruin_pillar.glb", target_size=(0.80, 0.80, 2.40), tex_size=512, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def build_star_lantern():
    """Wrought-bronze standing lamp post with warm glowing golden glass lantern, @box(0.5, 1.3, 0.5)."""
    reset_scene()
    P = make_palette(z_min=-0.65, z_max=0.65)
    objs = []

    # Flared octagonal bronze base (width 0.50, z = -0.65 .. -0.45)
    objs.append(add_cyl("foot_plate", 0.25, 0.21, 0.08, verts=8, loc=(0, 0, -0.61), rot=(0, 0, math.pi / 8), mat=P["obsidian"], smooth=False))
    objs.append(add_cyl("foot_cone", 0.19, 0.09, 0.16, verts=8, loc=(0, 0, -0.49), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))
    objs.append(add_torus("foot_ring", 0.11, 0.022, loc=(0, 0, -0.40), mat=P["gold"]))

    # Slender wrought-bronze post with decorative brass collars
    objs.append(add_cyl("post", 0.052, 0.042, 0.62, verts=12, loc=(0, 0, -0.10), mat=P["bronze"]))
    for cz in (-0.22, 0.02, 0.18):
        objs.append(add_torus(f"collar_{cz}", 0.062, 0.018, loc=(0, 0, cz), mat=P["gold"]))

    # Lantern cradle cup (z = +0.20 .. +0.26)
    objs.append(add_cyl("lantern_cup", 0.06, 0.16, 0.09, verts=8, loc=(0, 0, 0.24), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))
    objs.append(add_torus("lantern_rim_b", 0.16, 0.020, loc=(0, 0, 0.285), mat=P["gold"]))

    # Warm radiant golden glass lamp core
    objs.append(add_cyl("lamp_glass", 0.125, 0.145, 0.24, verts=8, loc=(0, 0, 0.41), rot=(0, 0, math.pi / 8), mat=P["glow_gold"], smooth=False))
    objs.append(add_sphere("lamp_flame", 0.10, segs=16, rings=10, loc=(0, 0, 0.41), mat=P["glow_gold"]))

    # 4 wrought-bronze corner lantern struts framing the glowing glass
    for i in range(4):
        a = i * math.pi * 0.5 + math.pi * 0.25
        objs.append(add_cyl(f"strut_{i}", 0.018, 0.018, 0.28, verts=8, loc=(0.165 * math.cos(a), 0.165 * math.sin(a), 0.41), mat=P["obsidian"]))

    # Peaked bronze roof cap & star finial reaching +0.65
    objs.append(add_torus("lantern_rim_t", 0.18, 0.022, loc=(0, 0, 0.535), mat=P["gold"]))
    objs.append(add_cyl("cap_roof", 0.20, 0.04, 0.11, verts=8, loc=(0, 0, 0.59), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))
    objs.append(add_crystal("cap_finial", 0.042, 0.11, sides=4, loc=(0, 0, 0.66), mat=P["gold"]))

    finalize_bake_and_export(objs, "star_lantern.glb", target_size=(0.50, 0.50, 1.30), tex_size=512, fit_mode="uniform", split_angle_deg=38.0, samples=16)


if __name__ == "__main__":
    build_portal_arch()
    build_sentinel_drone()
    build_void_spikes()
    build_heart_cell()
    _build_lighthouse("lighthouse_off.glb", lit=False)
    _build_lighthouse("lighthouse_lit.glb", lit=True)
    build_ruin_pillar()
    build_star_lantern()
    print("BATCH 2 COMPLETE (8 models)")
