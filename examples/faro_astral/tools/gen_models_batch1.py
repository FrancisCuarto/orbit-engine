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
    make_stylized_mat,
    add_box,
    add_cyl,
    add_sphere,
    add_torus,
    add_crystal,
    add_gear,
    set_planar_uv,
    finalize_bake_and_export,
)


def build_lumen_bot():
    """Explorer automaton of porcelain & antique bronze, @box(0.7, 1.0, 0.7).
       Front faces -Y (glTF +Z).
    """
    reset_scene()
    P = make_palette(z_min=-0.50, z_max=0.50)
    visor_mat = make_decal_mat("VisorDecal", "lumen_visor_decal.png", ao_color="#0e1428", ao_strength=0.18, boost=1.12)
    objs = []

    # Sturdy bronze boots with flared cuffs & glowing cyan soles
    for sx in (-0.135, 0.135):
        # Boot foot (slightly forward toward -Y)
        objs.append(add_box(f"boot_foot_{sx}", (0.17, 0.24, 0.10), loc=(sx, -0.025, -0.44), mat=P["bronze"], bevel=0.025, smooth=True))
        # Cyan sole accent trim
        objs.append(add_box(f"boot_sole_{sx}", (0.18, 0.25, 0.028), loc=(sx, -0.025, -0.486), mat=P["glow_cyan"], bevel=0.008))
        # Toe cap copper accent
        objs.append(add_sphere(f"boot_toe_{sx}", 0.068, segs=16, rings=10, loc=(sx, -0.11, -0.43), scale=(1.1, 0.85, 0.72), mat=P["copper"]))
        # Ankle cuff + lower leg
        objs.append(add_cyl(f"leg_cuff_{sx}", 0.072, 0.062, 0.14, verts=16, loc=(sx, 0.0, -0.32), mat=P["obsidian"]))
        objs.append(add_torus(f"leg_ring_{sx}", 0.066, 0.015, loc=(sx, 0.0, -0.36), mat=P["gold"]))
        # Knee joint
        objs.append(add_sphere(f"knee_{sx}", 0.056, segs=14, rings=10, loc=(sx, -0.01, -0.24), mat=P["bronze"]))

    # Pelvis & waist belt
    objs.append(add_cyl("pelvis", 0.18, 0.19, 0.10, verts=20, loc=(0, 0, -0.18), mat=P["bronze"]))
    objs.append(add_torus("waist_ring", 0.195, 0.022, loc=(0, 0, -0.13), mat=P["gold"]))
    # Belt buckle
    objs.append(add_box("buckle", (0.09, 0.05, 0.07), loc=(0, -0.195, -0.13), mat=P["gold"], bevel=0.012))

    # Porcelain-and-bronze rounded chest torso
    objs.append(add_cyl("torso_core", 0.19, 0.22, 0.26, verts=24, loc=(0, 0, 0.01), mat=P["porcelain"], bevel=0.025))
    # Bronze breastplate trim bands
    objs.append(add_torus("chest_collar", 0.19, 0.028, loc=(0, 0, 0.135), mat=P["bronze"]))
    objs.append(add_torus("neck_gold", 0.135, 0.018, loc=(0, 0, 0.165), mat=P["gold"]))

    # Riveted pectoral energy core (front -Y)
    objs.append(add_cyl("core_bezel", 0.105, 0.092, 0.055, verts=20, loc=(0, -0.20, 0.025), rot=(math.pi / 2, 0, 0), mat=P["bronze"]))
    objs.append(add_torus("core_ring", 0.088, 0.014, loc=(0, -0.222, 0.025), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    objs.append(add_sphere("core_orb", 0.068, segs=18, rings=12, loc=(0, -0.22, 0.025), scale=(1.0, 0.55, 1.0), mat=P["glow_cyan"]))
    # 6 brass rivets around chest core
    for i in range(6):
        a = i * math.tau / 6.0
        objs.append(add_sphere(f"rivet_{i}", 0.013, segs=10, rings=8, loc=(0.096 * math.cos(a), -0.224, 0.025 + 0.096 * math.sin(a)), mat=P["gold"]))

    # Star Compass Backpack on back (+Y)
    objs.append(add_cyl("pack_housing", 0.155, 0.14, 0.11, verts=20, loc=(0, 0.21, 0.02), rot=(math.pi / 2, 0, 0), mat=P["bronze"]))
    objs.append(add_torus("pack_ring", 0.145, 0.020, loc=(0, 0.265, 0.02), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    objs.append(add_cyl("pack_dial", 0.12, 0.12, 0.025, verts=20, loc=(0, 0.262, 0.02), rot=(math.pi / 2, 0, 0), mat=P["obsidian"]))
    # 4-point compass star on back
    objs.append(add_box("pack_star_v", (0.032, 0.025, 0.19), loc=(0, 0.278, 0.02), mat=P["gold"], bevel=0.005))
    objs.append(add_box("pack_star_h", (0.19, 0.025, 0.032), loc=(0, 0.278, 0.02), mat=P["gold"], bevel=0.005))
    objs.append(add_sphere("pack_gem", 0.036, segs=14, rings=10, loc=(0, 0.285, 0.02), mat=P["glow_cyan"]))

    # Copper pauldrons, arms & mittens
    for sx in (-1, 1):
        px = sx * 0.255
        # Shoulder pauldron dome
        objs.append(add_sphere(f"pauldron_{sx}", 0.098, segs=18, rings=12, loc=(px, 0.0, 0.095), scale=(1.0, 1.05, 0.85), mat=P["copper"]))
        objs.append(add_torus(f"pauldron_rim_{sx}", 0.088, 0.015, loc=(px, 0.0, 0.055), rot=(0, sx * 0.25, 0), mat=P["gold"]))
        # Upper & lower arm
        objs.append(add_cyl(f"arm_{sx}", 0.052, 0.058, 0.19, verts=16, loc=(sx * 0.285, -0.015, -0.045), rot=(0.12, sx * -0.14, 0), mat=P["porcelain"]))
        # Wrist cuff + bronze mitten hand
        objs.append(add_torus(f"wrist_{sx}", 0.054, 0.014, loc=(sx * 0.30, -0.03, -0.14), mat=P["gold"]))
        objs.append(add_sphere(f"hand_{sx}", 0.062, segs=14, rings=10, loc=(sx * 0.30, -0.038, -0.185), scale=(0.95, 1.05, 1.1), mat=P["bronze"]))

    # Domed Porcelain Helmet + Brass Crest + Glowing Cyan Visor
    objs.append(add_sphere("head_dome", 0.225, segs=28, rings=18, loc=(0, 0.0, 0.305), scale=(1.04, 1.02, 0.96), mat=P["porcelain"]))
    # Brass headband & ear domes
    objs.append(add_torus("head_band", 0.228, 0.018, loc=(0, 0.0, 0.295), mat=P["bronze"]))
    for sx in (-1, 1):
        objs.append(add_cyl(f"ear_{sx}", 0.062, 0.045, 0.055, verts=16, loc=(sx * 0.235, 0.0, 0.30), rot=(0, math.pi / 2, 0), mat=P["bronze"]))
        objs.append(add_sphere(f"ear_cap_{sx}", 0.032, segs=12, rings=8, loc=(sx * 0.26, 0.0, 0.30), mat=P["gold"]))

    # Brass forehead crest + astral finial antenna reaching +0.50
    objs.append(add_box("crest_fin", (0.042, 0.24, 0.08), loc=(0, 0.01, 0.48), mat=P["gold"], bevel=0.012))
    objs.append(add_cyl("antenna_stem", 0.022, 0.014, 0.09, verts=12, loc=(0, 0.0, 0.525), mat=P["bronze"]))
    objs.append(add_sphere("antenna_orb", 0.036, segs=14, rings=10, loc=(0, 0.0, 0.575), mat=P["glow_cyan"]))

    # Recessed Visor Frame + Curved Front Visor Plate mapped with lumen_visor_decal.png
    objs.append(add_torus("visor_frame", 0.145, 0.024, major_segs=28, minor_segs=10, loc=(0, -0.19, 0.30), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    visor = add_sphere("visor_glass", 0.142, segs=24, rings=14, loc=(0, -0.185, 0.30), scale=(1.02, 0.42, 0.90), mat=visor_mat)
    set_planar_uv(visor, "UVDecal", axis="Y", bounds=(-0.145, 0.145, 0.175, 0.425))
    objs.append(visor)

    finalize_bake_and_export(objs, "lumen_bot.glb", target_size=(0.70, 0.70, 1.00), tex_size=1024, fit_mode="uniform", samples=16)


def _build_island_block(filename, w, d, h, tex_size=1024, seed=11):
    """Builds a floating carved-limestone island block whose flat top spans exact W x D."""
    reset_scene()
    P = make_palette(z_min=-h * 0.5, z_max=h * 0.5)
    top_mat = make_decal_mat("IslandTopDecal", "island_top_decal.png", ao_color="#2a2d45", ao_strength=0.35, ao_dist=0.5)
    objs = []

    top_h = h * 0.18
    frieze_h = h * 0.24
    rock_h = h - top_h - frieze_h
    z_top = h * 0.5

    # 1. Flat top carved limestone slab covering full W x D
    top_slab = add_box("top_slab", (w, d, top_h), loc=(0, 0, z_top - top_h * 0.5), mat=top_mat, bevel=0.025, smooth=False)
    set_planar_uv(top_slab, "UVDecal", axis="Z", bounds=(-w * 0.5, w * 0.5, -d * 0.5, d * 0.5))
    objs.append(top_slab)

    # 2. Stepped sculpted frieze underneath slab
    frieze_z = z_top - top_h - frieze_h * 0.5
    objs.append(add_box("frieze_main", (w * 0.94, d * 0.94, frieze_h), loc=(0, 0, frieze_z), mat=P["limestone"], bevel=0.02))
    # Golden inlaid molding band around frieze
    objs.append(add_box("gold_trim", (w * 0.965, d * 0.965, frieze_h * 0.18), loc=(0, 0, frieze_z + frieze_h * 0.25), mat=P["gold"], bevel=0.008))
    # Recessed dark stone frieze panels + bronze corner clasps
    for sx in (-1, 1):
        for sy in (-1, 1):
            objs.append(add_box(
                f"corner_clasp_{sx}_{sy}",
                (w * 0.11, d * 0.11, frieze_h * 1.08),
                loc=(sx * (w * 0.455), sy * (d * 0.455), frieze_z + 0.01),
                mat=P["bronze"], bevel=0.015,
            ))
            # Rivet stud on each corner
            objs.append(add_sphere(
                f"corner_stud_{sx}_{sy}",
                min(w, d) * 0.028, segs=10, rings=8,
                loc=(sx * (w * 0.485), sy * (d * 0.485), frieze_z),
                mat=P["gold"],
            ))
    # Decorative carved pilasters along sides
    n_pil = 3 if w >= 3.0 else 1
    for i in range(n_pil):
        off = (i - (n_pil - 1) * 0.5) * (w * 0.26)
        for sy in (-1, 1):
            objs.append(add_box(f"pil_y_{i}_{sy}", (w * 0.07, 0.08, frieze_h * 0.78), loc=(off, sy * (d * 0.475), frieze_z - 0.02), mat=P["stone_dark"], bevel=0.01))
        for sx in (-1, 1):
            objs.append(add_box(f"pil_x_{i}_{sx}", (0.08, d * 0.07, frieze_h * 0.78), loc=(sx * (w * 0.475), off, frieze_z - 0.02), mat=P["stone_dark"], bevel=0.01))

    # 3. Gently tapered craggy rocky/mossy floating base reaching exact -h/2
    rng = random.Random(seed)
    bm = bmesh.new()
    z_rock_top = z_top - top_h - frieze_h + 0.04
    z_rock_mid = z_rock_top - rock_h * 0.48
    z_rock_bot = -h * 0.5

    segs = 12
    ring_top = []
    ring_mid = []
    ring_bot = []
    for i in range(segs):
        a = i * math.tau / segs + math.pi / segs
        # Square-ish superellipse profile so it hugs the frieze cleanly
        ca, sa = math.cos(a), math.sin(a)
        p = 0.65
        sx = math.copysign(abs(ca) ** p, ca)
        sy = math.copysign(abs(sa) ** p, sa)
        jt = 1.0 + rng.uniform(-0.04, 0.03)
        jm = 1.0 + rng.uniform(-0.10, 0.09)
        jb = 1.0 + rng.uniform(-0.12, 0.12)
        ring_top.append(bm.verts.new((sx * w * 0.46 * jt, sy * d * 0.46 * jt, z_rock_top)))
        ring_mid.append(bm.verts.new((sx * w * 0.36 * jm, sy * d * 0.36 * jm, z_rock_mid + rng.uniform(-0.06, 0.06))))
        ring_bot.append(bm.verts.new((sx * w * 0.18 * jb, sy * d * 0.18 * jb, z_rock_bot + 0.08 + rng.uniform(-0.04, 0.04))))

    tip = bm.verts.new((0.0, 0.0, z_rock_bot))
    top_c = bm.verts.new((0.0, 0.0, z_rock_top))
    for i in range(segs):
        j = (i + 1) % segs
        bm.faces.new((ring_mid[i], ring_mid[j], ring_top[j], ring_top[i]))
        bm.faces.new((ring_bot[i], ring_bot[j], ring_mid[j], ring_mid[i]))
        bm.faces.new((ring_bot[j], ring_bot[i], tip))
        bm.faces.new((ring_top[i], ring_top[j], top_c))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    rmesh = bpy.data.meshes.new("rock_base")
    bm.to_mesh(rmesh)
    bm.free()
    rock_obj = bpy.data.objects.new("rock_base", rmesh)
    bpy.context.collection.objects.link(rock_obj)
    rock_obj.data.materials.append(P["rock_moss"])
    for poly in rock_obj.data.polygons:
        poly.use_smooth = False
    objs.append(rock_obj)

    # Secondary jutting crystal/rock clusters on underside for rich silhouette
    for k in range(4):
        ka = k * math.pi * 0.5 + 0.38
        rad = min(w, d) * 0.24
        objs.append(add_cyl(
            f"under_crag_{k}", min(w, d) * 0.11, min(w, d) * 0.03, rock_h * 0.72,
            verts=6, loc=(rad * math.cos(ka), rad * math.sin(ka), z_rock_mid - 0.06),
            rot=(rng.uniform(-0.18, 0.18), rng.uniform(-0.18, 0.18), ka),
            mat=P["stone_dark"], smooth=False,
        ))

    finalize_bake_and_export(objs, filename, target_size=(w, d, h), tex_size=tex_size, fit_mode="exact", split_angle_deg=35.0, samples=16)


def build_bridge_platform():
    """Levitating bronze & crystal moving platform, @box(2.2, 0.45, 2.2)."""
    reset_scene()
    P = make_palette(z_min=-0.225, z_max=0.225)
    comp_mat = make_decal_mat("CompassDecal", "bridge_compass_decal.png", ao_color="#1b2342", ao_strength=0.25, ao_dist=0.3)
    objs = []

    w, d, h = 2.2, 2.2, 0.45
    # Top beveled deck covering full 2.2 x 2.2
    deck = add_box("deck", (w, d, 0.15), loc=(0, 0, 0.15), mat=comp_mat, bevel=0.035, smooth=False)
    set_planar_uv(deck, "UVDecal", axis="Z", bounds=(-w * 0.5, w * 0.5, -d * 0.5, d * 0.5))
    objs.append(deck)

    # Side bronze bumper rails + glowing cyan energy strip
    objs.append(add_box("bronze_chassis", (w * 0.94, d * 0.94, 0.13), loc=(0, 0, 0.025), mat=P["bronze"], bevel=0.02))
    objs.append(add_box("cyan_strip", (w * 0.96, d * 0.96, 0.048), loc=(0, 0, 0.03), mat=P["glow_cyan"], bevel=0.008))
    objs.append(add_box("gold_belt", (w * 0.985, d * 0.985, 0.025), loc=(0, 0, 0.088), mat=P["gold"], bevel=0.006))

    # Tapered underside hull
    objs.append(add_cyl("under_hull", 0.62, 0.92, 0.14, verts=8, loc=(0, 0, -0.09), rot=(0, 0, math.pi / 8), mat=P["obsidian"], smooth=False))
    objs.append(add_torus("under_ring", 0.48, 0.035, loc=(0, 0, -0.14), mat=P["gold"]))
    objs.append(add_sphere("under_core", 0.24, segs=16, rings=10, loc=(0, 0, -0.14), scale=(1, 1, 0.42), mat=P["glow_cyan"]))

    # 4 Corner Levitation Thrusters reaching z = -0.225
    for sx in (-1, 1):
        for sy in (-1, 1):
            tx, ty = sx * 0.84, sy * 0.84
            objs.append(add_cyl(f"thruster_pod_{sx}_{sy}", 0.17, 0.21, 0.16, verts=12, loc=(tx, ty, -0.095), mat=P["bronze"]))
            objs.append(add_torus(f"thruster_rim_{sx}_{sy}", 0.175, 0.026, loc=(tx, ty, -0.155), mat=P["gold"]))
            objs.append(add_cyl(f"thruster_nozzle_{sx}_{sy}", 0.11, 0.15, 0.06, verts=14, loc=(tx, ty, -0.195), mat=P["glow_cyan"]))

    finalize_bake_and_export(objs, "bridge_platform.glb", target_size=(w, d, h), tex_size=1024, fit_mode="exact", split_angle_deg=38.0, samples=16)


def build_astral_shard():
    """Faceted cyan-white octahedral star crystal inside two crossed golden astrolabe rings, @sphere(0.45)."""
    reset_scene()
    P = make_palette(z_min=-0.45, z_max=0.45)
    objs = []

    # Central faceted octahedral star crystal (radiant cyan-white)
    objs.append(add_crystal("main_crystal", 0.23, 0.62, sides=6, loc=(0, 0, 0), mat=P["glow_cyan"], top_ratio=0.50))
    # Inner golden equatorial collar clasp hugging the crystal
    objs.append(add_torus("crystal_collar", 0.235, 0.020, major_segs=24, minor_segs=10, loc=(0, 0, 0), mat=P["gold"]))

    # Two intersecting tilted golden astrolabe rings
    objs.append(add_torus("astro_ring_1", 0.41, 0.026, major_segs=40, minor_segs=12, loc=(0, 0, 0), rot=(math.radians(32), math.radians(24), 0), mat=P["gold"]))
    objs.append(add_torus("astro_ring_2", 0.36, 0.022, major_segs=36, minor_segs=12, loc=(0, 0, 0), rot=(math.radians(-42), math.radians(52), math.radians(15)), mat=P["bronze"]))

    # 4 cardinal golden star beads on outer astrolabe ring
    rot1 = bpy.data.objects["astro_ring_1"].rotation_euler.to_matrix()
    for i in range(4):
        a = i * math.pi * 0.5
        p = rot1 @ Vector((0.41 * math.cos(a), 0.41 * math.sin(a), 0.0))
        objs.append(add_crystal(f"ring_star_{i}", 0.045, 0.11, sides=4, loc=p, mat=P["glow_gold"]))

    finalize_bake_and_export(objs, "astral_shard.glb", target_size=(0.90, 0.90, 0.90), tex_size=512, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def _build_rune_switch(filename, active=False):
    """Ancient stone pedestal with bronze gears and sunken (off) or elevated glowing (on) crystal, @box(0.9, 0.75, 0.9)."""
    reset_scene()
    P = make_palette(z_min=-0.375, z_max=0.375)
    objs = []

    # Stepped octagonal limestone base (z = -0.375 .. +0.08)
    objs.append(add_cyl("ped_foot", 0.45, 0.41, 0.12, verts=8, loc=(0, 0, -0.315), rot=(0, 0, math.pi / 8), mat=P["stone_dark"], smooth=False))
    objs.append(add_cyl("ped_body", 0.37, 0.34, 0.28, verts=8, loc=(0, 0, -0.115), rot=(0, 0, math.pi / 8), mat=P["limestone"], smooth=False))
    objs.append(add_cyl("ped_cap", 0.39, 0.36, 0.09, verts=8, loc=(0, 0, 0.065), rot=(0, 0, math.pi / 8), mat=P["bronze"], smooth=False))

    # 4 vertical rune channels on the stone sides (dark indigo when off, glowing cyan/gold when on)
    rune_mat = P["glow_cyan"] if active else P["obsidian"]
    trim_mat = P["glow_gold"] if active else P["bronze"]
    for i in range(4):
        a = i * math.pi * 0.5
        rx, ry = 0.35 * math.cos(a), 0.35 * math.sin(a)
        objs.append(add_box(f"rune_ch_{i}", (0.065, 0.065, 0.25), loc=(rx, ry, -0.11), rot=(0, 0, a), mat=rune_mat, bevel=0.008))
        # Side ornamental bronze gear
        ga = a + math.pi * 0.25
        gx, gy = 0.365 * math.cos(ga), 0.365 * math.sin(ga)
        objs.append(add_gear(f"side_gear_{i}", 0.115, 0.085, 0.04, teeth=10, loc=(gx, gy, -0.12), rot=(math.pi / 2, 0, ga + math.pi / 2), mat=P["bronze"]))
        objs.append(add_sphere(f"gear_hub_{i}", 0.032, segs=10, rings=8, loc=(0.385 * math.cos(ga), 0.385 * math.sin(ga), -0.12), mat=P["gold"]))

    # Top interlocking horizontal bronze gear ring & 4 cradle prongs
    objs.append(add_gear("top_gear", 0.34, 0.27, 0.045, teeth=16, loc=(0, 0, 0.125), mat=P["gold"] if active else P["bronze"]))
    objs.append(add_torus("socket_ring", 0.19, 0.028, loc=(0, 0, 0.155), mat=trim_mat))
    for i in range(4):
        a = i * math.pi * 0.5 + math.pi * 0.25
        px, py = 0.20 * math.cos(a), 0.20 * math.sin(a)
        objs.append(add_box(f"prong_{i}", (0.048, 0.048, 0.22), loc=(px, py, 0.24), rot=(0.24 * math.sin(a), -0.24 * math.cos(a), a), mat=P["gold"], bevel=0.008))

    # Top glowing ring pad when active
    objs.append(add_cyl("top_pad", 0.18, 0.18, 0.025, verts=16, loc=(0, 0, 0.135), mat=P["glow_cyan"] if active else P["obsidian"]))

    # Crystal: sunken dark indigo when OFF; elevated radiant cyan+gold halo ring when ON
    # Both share exact Z extent [-0.375, +0.375] so pedestal never changes scale between states!
    if active:
        objs.append(add_crystal("switch_crystal", 0.15, 0.34, sides=6, loc=(0, 0, 0.205), mat=P["glow_cyan"]))
        objs.append(add_torus("halo_ring", 0.22, 0.020, loc=(0, 0, 0.225), rot=(math.radians(20), math.radians(-16), 0), mat=P["glow_gold"]))
        objs.append(add_torus("cradle_crown", 0.16, 0.014, loc=(0, 0, 0.361), mat=P["glow_gold"]))
    else:
        objs.append(add_crystal("switch_crystal", 0.135, 0.20, sides=6, loc=(0, 0, 0.145), mat=P["dark_crystal"]))
        objs.append(add_torus("cradle_crown", 0.16, 0.014, loc=(0, 0, 0.361), mat=P["bronze"]))

    finalize_bake_and_export(objs, filename, target_size=(0.90, 0.90, 0.75), tex_size=512, fit_mode="uniform", split_angle_deg=38.0, samples=16)


def build_energy_gate_closed():
    """Two carved stone-and-bronze obelisks joined by crimson/amber energy bars, @box(2.4, 2.2, 0.5)."""
    reset_scene()
    P = make_palette(z_min=-1.1, z_max=1.1)
    objs = []

    # Twin obelisks at x = -0.96 and +0.96
    for sx in (-1, 1):
        ox = sx * 0.96
        # Stepped plinth
        objs.append(add_box(f"ob_plinth_{sx}", (0.48, 0.50, 0.24), loc=(ox, 0, -0.98), mat=P["stone_dark"], bevel=0.02))
        objs.append(add_box(f"ob_collar_{sx}", (0.42, 0.44, 0.10), loc=(ox, 0, -0.82), mat=P["bronze"], bevel=0.015))
        # Tapered limestone obelisk shaft
        objs.append(add_cyl(f"ob_shaft_{sx}", 0.25, 0.19, 1.56, verts=4, loc=(ox, 0, 0.0), rot=(0, 0, math.pi / 4), mat=P["limestone"], smooth=False))
        # Bronze trim bands & crimson emitter sockets facing inward
        for bz in (-0.52, -0.10, 0.32, 0.70):
            objs.append(add_box(f"ob_band_{sx}_{bz}", (0.37, 0.37, 0.08), loc=(ox, 0, bz), mat=P["bronze"], bevel=0.012))
            objs.append(add_cyl(
                f"emitter_{sx}_{bz}", 0.072, 0.055, 0.12, verts=12,
                loc=(ox - sx * 0.19, 0, bz), rot=(0, math.pi / 2, 0), mat=P["gold"],
            ))
            objs.append(add_sphere(f"emit_glow_{sx}_{bz}", 0.062, segs=12, rings=8, loc=(ox - sx * 0.24, 0, bz), mat=P["glow_crimson"]))
        # Crown bronze cap & pointed crystal finial reaching +1.1
        objs.append(add_box(f"ob_cap_{sx}", (0.36, 0.36, 0.10), loc=(ox, 0, 0.82), mat=P["bronze"], bevel=0.015))
        objs.append(add_crystal(f"ob_finial_{sx}", 0.12, 0.28, sides=4, loc=(ox, 0, 0.96), mat=P["glow_crimson"]))

    # 4 Horizontal crimson/amber energy laser bars + central lock medallion
    for idx, bz in enumerate((-0.52, -0.10, 0.32, 0.70)):
        objs.append(add_cyl(f"bar_outer_{idx}", 0.052, 0.052, 1.56, verts=12, loc=(0, 0, bz), rot=(0, math.pi / 2, 0), mat=P["glow_crimson"]))
        # Alternating amber gold highlight rings along bar
        for rx in (-0.45, 0.0, 0.45):
            objs.append(add_torus(f"bar_pulse_{idx}_{rx}", 0.064, 0.016, major_segs=16, minor_segs=8, loc=(rx, 0, bz), rot=(0, math.pi / 2, 0), mat=P["glow_gold"]))

    # Central energy barrier lattice struts & glowing amber lock sigil
    for vx in (-0.36, 0.36):
        objs.append(add_cyl(f"v_beam_{vx}", 0.026, 0.026, 1.24, verts=10, loc=(vx, 0, 0.09), mat=P["glow_gold"]))
    objs.append(add_torus("lock_ring", 0.24, 0.032, loc=(0, 0, 0.10), rot=(math.pi / 2, 0, 0), mat=P["gold"]))
    objs.append(add_crystal("lock_core", 0.14, 0.30, sides=6, loc=(0, 0, 0.10), mat=P["glow_crimson"]))

    finalize_bake_and_export(objs, "energy_gate_closed.glb", target_size=(2.40, 0.50, 2.20), tex_size=1024, fit_mode="uniform", split_angle_deg=38.0, samples=16)


if __name__ == "__main__":
    build_lumen_bot()
    _build_island_block("island_stone.glb", 4.0, 4.0, 1.2, tex_size=1024, seed=11)
    _build_island_block("island_tile.glb", 2.0, 2.0, 1.0, tex_size=512, seed=29)
    build_bridge_platform()
    build_astral_shard()
    _build_rune_switch("rune_switch_off.glb", active=False)
    _build_rune_switch("rune_switch_on.glb", active=True)
    build_energy_gate_closed()
    print("BATCH 1 COMPLETE (8 models)")
