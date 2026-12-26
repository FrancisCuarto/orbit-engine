import math
import os
import tempfile
import bpy
import bmesh
from mathutils import Vector, Matrix, Euler

ASSETS_DIR = os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "assets")
DECALS_DIR = os.path.join(tempfile.gettempdir(), "faro_astral", "decals")
BAKE_TMP_DIR = os.path.join(tempfile.gettempdir(), "faro_astral", "baked_pngs")
os.makedirs(ASSETS_DIR, exist_ok=True)
os.makedirs(BAKE_TMP_DIR, exist_ok=True)


def reset_scene():
    bpy.ops.wm.read_factory_settings(use_empty=True)
    scene = bpy.context.scene
    scene.render.engine = 'CYCLES'
    scene.cycles.device = 'CPU'
    scene.cycles.samples = 16
    scene.cycles.use_denoising = False
    scene.cycles.max_bounces = 2
    scene.view_settings.view_transform = 'Standard'
    scene.view_settings.look = 'None'
    scene.view_settings.exposure = 0.0
    scene.view_settings.gamma = 1.0


def srgb_to_linear(c):
    if c <= 0.04045:
        return c / 12.92
    return ((c + 0.055) / 1.055) ** 2.4


def hex_lin(hex_str):
    h = hex_str.lstrip('#')
    r = srgb_to_linear(int(h[0:2], 16) / 255.0)
    g = srgb_to_linear(int(h[2:4], 16) / 255.0)
    b = srgb_to_linear(int(h[4:6], 16) / 255.0)
    return (r, g, b, 1.0)


def make_stylized_mat(
    name,
    color_top,
    color_bot,
    color_ao,
    color_edge=None,
    noise_scale=6.0,
    noise_strength=0.14,
    ao_dist=0.38,
    ao_power=1.35,
    edge_strength=0.35,
    z_min=-0.6,
    z_max=0.6,
    emissive_boost=1.0,
    use_voronoi=False,
):
    """Creates a Cycles Emission shader combining:
       - Vertical Z warm/cool gradient
       - 3D Object-space procedural texture (Noise or Voronoi)
       - Raytraced Ambient Occlusion crevice tinting
       - Pointiness edge-bevel highlights
    """
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    emit = nt.nodes.new("ShaderNodeEmission")
    emit.inputs["Strength"].default_value = emissive_boost

    tex_coord = nt.nodes.new("ShaderNodeTexCoord")
    sep_xyz = nt.nodes.new("ShaderNodeSeparateXYZ")
    nt.links.new(tex_coord.outputs["Object"], sep_xyz.inputs["Vector"])

    # Normalize Z to 0..1
    map_z = nt.nodes.new("ShaderNodeMapRange")
    map_z.clamp = True
    map_z.inputs["From Min"].default_value = z_min
    map_z.inputs["From Max"].default_value = z_max
    nt.links.new(sep_xyz.outputs["Z"], map_z.inputs["Value"])

    # Base vertical gradient
    mix_z = nt.nodes.new("ShaderNodeMix")
    mix_z.data_type = 'RGBA'
    mix_z.inputs["A"].default_value = hex_lin(color_bot)
    mix_z.inputs["B"].default_value = hex_lin(color_top)
    nt.links.new(map_z.outputs["Result"], mix_z.inputs["Factor"])

    # 3D procedural grain
    if use_voronoi:
        noise = nt.nodes.new("ShaderNodeTexVoronoi")
        noise.inputs["Scale"].default_value = noise_scale
        noise_out = noise.outputs["Distance"]
    else:
        noise = nt.nodes.new("ShaderNodeTexNoise")
        noise.inputs["Scale"].default_value = noise_scale
        noise.inputs["Detail"].default_value = 6.0
        noise.inputs["Roughness"].default_value = 0.62
        noise_out = noise.outputs["Fac"]
    nt.links.new(tex_coord.outputs["Object"], noise.inputs["Vector"])

    # Blend subtle dark/light grain
    grain_ramp = nt.nodes.new("ShaderNodeValToRGB")
    grain_ramp.color_ramp.elements[0].position = 0.25
    grain_ramp.color_ramp.elements[0].color = (0.76, 0.75, 0.80, 1.0)
    grain_ramp.color_ramp.elements[1].position = 0.78
    grain_ramp.color_ramp.elements[1].color = (1.16, 1.15, 1.12, 1.0)
    nt.links.new(noise_out, grain_ramp.inputs["Fac"])

    mix_grain = nt.nodes.new("ShaderNodeMix")
    mix_grain.data_type = 'RGBA'
    mix_grain.blend_type = 'MULTIPLY'
    mix_grain.inputs["Factor"].default_value = noise_strength
    nt.links.new(mix_z.outputs["Result"], mix_grain.inputs["A"])
    nt.links.new(grain_ramp.outputs["Color"], mix_grain.inputs["B"])

    # Raytraced Ambient Occlusion
    ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
    ao.samples = 12
    ao.only_local = False
    ao.inputs["Distance"].default_value = ao_dist

    ao_pow = nt.nodes.new("ShaderNodeMath")
    ao_pow.operation = 'POWER'
    ao_pow.inputs[1].default_value = ao_power
    nt.links.new(ao.outputs["AO"], ao_pow.inputs[0])

    mix_ao = nt.nodes.new("ShaderNodeMix")
    mix_ao.data_type = 'RGBA'
    mix_ao.inputs["A"].default_value = hex_lin(color_ao)
    nt.links.new(ao_pow.outputs["Value"], mix_ao.inputs["Factor"])
    nt.links.new(mix_grain.outputs["Result"], mix_ao.inputs["B"])

    final_socket = mix_ao.outputs["Result"]

    # Pointiness edge highlight
    if color_edge is not None and edge_strength > 0.0:
        geom = nt.nodes.new("ShaderNodeNewGeometry")
        edge_ramp = nt.nodes.new("ShaderNodeValToRGB")
        edge_ramp.color_ramp.elements[0].position = 0.515
        edge_ramp.color_ramp.elements[0].color = (0.0, 0.0, 0.0, 1.0)
        edge_ramp.color_ramp.elements[1].position = 0.62
        edge_ramp.color_ramp.elements[1].color = (1.0, 1.0, 1.0, 1.0)
        nt.links.new(geom.outputs["Pointiness"], edge_ramp.inputs["Fac"])

        edge_mul = nt.nodes.new("ShaderNodeMath")
        edge_mul.operation = 'MULTIPLY'
        edge_mul.inputs[1].default_value = edge_strength
        nt.links.new(edge_ramp.outputs["Color"], edge_mul.inputs[0])

        mix_edge = nt.nodes.new("ShaderNodeMix")
        mix_edge.data_type = 'RGBA'
        mix_edge.inputs["B"].default_value = hex_lin(color_edge)
        nt.links.new(edge_mul.outputs["Value"], mix_edge.inputs["Factor"])
        nt.links.new(final_socket, mix_edge.inputs["A"])
        final_socket = mix_edge.outputs["Result"]

    nt.links.new(final_socket, emit.inputs["Color"])
    nt.links.new(emit.outputs["Emission"], out.inputs["Surface"])
    return mat


def make_decal_mat(name, decal_filename, ao_color="#2a2d48", ao_strength=0.45, ao_dist=0.35, uv_layer="UVDecal", boost=1.0):
    """Samples a crisp 2D PIL decal on a dedicated planar UV layer, tinted with Cycles AO."""
    mat = bpy.data.materials.new(name)
    mat.use_nodes = True
    nt = mat.node_tree
    nt.nodes.clear()

    out = nt.nodes.new("ShaderNodeOutputMaterial")
    emit = nt.nodes.new("ShaderNodeEmission")
    emit.inputs["Strength"].default_value = boost

    uv_node = nt.nodes.new("ShaderNodeUVMap")
    uv_node.uv_map = uv_layer

    img_path = os.path.join(DECALS_DIR, decal_filename)
    img = bpy.data.images.load(img_path, check_existing=True)
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = img
    tex.extension = 'EXTEND'
    nt.links.new(uv_node.outputs["UV"], tex.inputs["Vector"])

    if ao_strength > 0.0:
        ao = nt.nodes.new("ShaderNodeAmbientOcclusion")
        ao.samples = 12
        ao.inputs["Distance"].default_value = ao_dist

        # Blend AO gently so decal stays crisp and vibrant
        ao_lerp = nt.nodes.new("ShaderNodeMix")
        ao_lerp.data_type = 'FLOAT'
        ao_lerp.inputs["A"].default_value = 1.0 - ao_strength
        ao_lerp.inputs["B"].default_value = 1.0
        nt.links.new(ao.outputs["AO"], ao_lerp.inputs["Factor"])

        mix_ao = nt.nodes.new("ShaderNodeMix")
        mix_ao.data_type = 'RGBA'
        mix_ao.inputs["A"].default_value = hex_lin(ao_color)
        nt.links.new(ao_lerp.outputs["Result"], mix_ao.inputs["Factor"])
        nt.links.new(tex.outputs["Color"], mix_ao.inputs["B"])
        nt.links.new(mix_ao.outputs["Result"], emit.inputs["Color"])
    else:
        nt.links.new(tex.outputs["Color"], emit.inputs["Color"])

    nt.links.new(emit.outputs["Emission"], out.inputs["Surface"])
    return mat


def make_palette(z_min=-0.6, z_max=0.6):
    """Returns a rich, high-contrast stylized Orbit palette for Faro Astral.
       Avoids white-washing glowing materials so cyan/gold/crimson/emerald pop vividly in wgpu.
    """
    return {
        "limestone": make_stylized_mat(
            "Limestone", "#eadec4", "#988f86", "#2c2b44", "#fff5de",
            noise_scale=5.5, noise_strength=0.25, ao_dist=0.50, ao_power=1.65,
            edge_strength=0.38, z_min=z_min, z_max=z_max,
        ),
        "stone_dark": make_stylized_mat(
            "StoneDark", "#7b788a", "#3d3f59", "#181b33", "#b8b3c9",
            noise_scale=6.5, noise_strength=0.28, ao_dist=0.48, ao_power=1.65,
            edge_strength=0.34, z_min=z_min, z_max=z_max,
        ),
        "rock_moss": make_stylized_mat(
            "RockMoss", "#5e6e6c", "#2c344d", "#14182e", "#829e94",
            noise_scale=4.2, noise_strength=0.38, ao_dist=0.60, ao_power=1.70,
            edge_strength=0.26, z_min=z_min, z_max=z_max, use_voronoi=True,
        ),
        "bronze": make_stylized_mat(
            "Bronze", "#d48b44", "#78421d", "#2c160e", "#ffca78",
            noise_scale=9.0, noise_strength=0.20, ao_dist=0.35, ao_power=1.60,
            edge_strength=0.45, z_min=z_min, z_max=z_max,
        ),
        "copper": make_stylized_mat(
            "Copper", "#e38b52", "#8f4425", "#381811", "#ffc994",
            noise_scale=8.0, noise_strength=0.18, ao_dist=0.32, ao_power=1.55,
            edge_strength=0.42, z_min=z_min, z_max=z_max,
        ),
        "gold": make_stylized_mat(
            "Gold", "#ffd45e", "#bf801d", "#52320c", "#fff0a8",
            noise_scale=10.0, noise_strength=0.14, ao_dist=0.28, ao_power=1.45,
            edge_strength=0.50, z_min=z_min, z_max=z_max,
        ),
        "porcelain": make_stylized_mat(
            "Porcelain", "#f5efe4", "#bdbdd1", "#4b5378", "#ffffff",
            noise_scale=12.0, noise_strength=0.06, ao_dist=0.28, ao_power=1.45,
            edge_strength=0.32, z_min=z_min, z_max=z_max,
        ),
        "obsidian": make_stylized_mat(
            "Obsidian", "#343d63", "#161b36", "#0a0d1f", "#6a7ab3",
            noise_scale=7.0, noise_strength=0.20, ao_dist=0.32, ao_power=1.55,
            edge_strength=0.48, z_min=z_min, z_max=z_max,
        ),
        "dark_crystal": make_stylized_mat(
            "DarkCrystal", "#3f4e94", "#181e45", "#0d112b", "#7a93ff",
            noise_scale=8.0, noise_strength=0.16, ao_dist=0.28, ao_power=1.40,
            edge_strength=0.45, z_min=z_min, z_max=z_max,
        ),
        "glow_cyan": make_stylized_mat(
            "GlowCyan", "#64f7ff", "#00b4e6", "#085a87", "#ccffff",
            noise_scale=5.0, noise_strength=0.10, ao_dist=0.18, ao_power=0.85,
            edge_strength=0.32, z_min=z_min, z_max=z_max, emissive_boost=1.0,
        ),
        "glow_gold": make_stylized_mat(
            "GlowGold", "#ffe466", "#ff9e1b", "#a64d08", "#fff5b8",
            noise_scale=5.0, noise_strength=0.10, ao_dist=0.18, ao_power=0.85,
            edge_strength=0.32, z_min=z_min, z_max=z_max, emissive_boost=1.0,
        ),
        "glow_crimson": make_stylized_mat(
            "GlowCrimson", "#ff4733", "#c90e2e", "#4d0618", "#ffaa44",
            noise_scale=6.0, noise_strength=0.12, ao_dist=0.18, ao_power=0.95,
            edge_strength=0.30, z_min=z_min, z_max=z_max, emissive_boost=1.0,
        ),
        "glow_void": make_stylized_mat(
            "GlowVoid", "#f21d6b", "#5c1061", "#1d0629", "#ff66a8",
            noise_scale=7.0, noise_strength=0.16, ao_dist=0.22, ao_power=1.15,
            edge_strength=0.34, z_min=z_min, z_max=z_max, emissive_boost=1.0,
        ),
        "glow_emerald": make_stylized_mat(
            "GlowEmerald", "#4dff9e", "#00b35c", "#055232", "#b8ffd8",
            noise_scale=6.0, noise_strength=0.12, ao_dist=0.18, ao_power=0.90,
            edge_strength=0.28, z_min=z_min, z_max=z_max, emissive_boost=1.0,
        ),
    }


def _finish_obj(obj, mat, smooth=True, bevel=0.0, bevel_segs=2):
    if mat is not None:
        obj.data.materials.clear()
        obj.data.materials.append(mat)
    if bevel > 0.0:
        mod = obj.modifiers.new("Bevel", 'BEVEL')
        mod.width = bevel
        mod.segments = bevel_segs
        mod.limit_method = 'ANGLE'
        mod.angle_limit = math.radians(32.0)
        bpy.context.view_layer.objects.active = obj
        bpy.ops.object.modifier_apply(modifier=mod.name)
    for p in obj.data.polygons:
        p.use_smooth = smooth
    return obj


def add_box(name, size, loc=(0, 0, 0), rot=(0, 0, 0), mat=None, bevel=0.0, smooth=False):
    bpy.ops.mesh.primitive_cube_add(size=1.0, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    obj.scale = size
    bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return _finish_obj(obj, mat, smooth=smooth, bevel=bevel)


def add_cyl(name, r1, r2, depth, verts=24, loc=(0, 0, 0), rot=(0, 0, 0), mat=None, bevel=0.0, smooth=True):
    bpy.ops.mesh.primitive_cone_add(
        vertices=verts, radius1=r1, radius2=r2, depth=depth, location=loc, rotation=rot
    )
    obj = bpy.context.active_object
    obj.name = name
    return _finish_obj(obj, mat, smooth=smooth, bevel=bevel)


def add_sphere(name, radius, segs=24, rings=16, loc=(0, 0, 0), scale=(1, 1, 1), rot=(0, 0, 0), mat=None, smooth=True):
    bpy.ops.mesh.primitive_uv_sphere_add(segments=segs, ring_count=rings, radius=radius, location=loc, rotation=rot)
    obj = bpy.context.active_object
    obj.name = name
    if scale != (1, 1, 1):
        obj.scale = scale
        bpy.ops.object.transform_apply(location=False, rotation=False, scale=True)
    return _finish_obj(obj, mat, smooth=smooth)


def add_torus(name, major_r, minor_r, major_segs=36, minor_segs=14, loc=(0, 0, 0), rot=(0, 0, 0), mat=None, smooth=True):
    bpy.ops.mesh.primitive_torus_add(
        major_radius=major_r, minor_radius=minor_r,
        major_segments=major_segs, minor_segments=minor_segs,
        location=loc, rotation=rot,
    )
    obj = bpy.context.active_object
    obj.name = name
    return _finish_obj(obj, mat, smooth=smooth)


def add_crystal(name, radius, height, sides=6, loc=(0, 0, 0), rot=(0, 0, 0), mat=None, top_ratio=0.55):
    """Creates a faceted bipyramid crystal with crisp hard normals."""
    bm = bmesh.new()
    mid_z = height * (0.5 - top_ratio)
    top_v = bm.verts.new((0, 0, height * 0.5))
    bot_v = bm.verts.new((0, 0, -height * 0.5))
    ring = []
    for i in range(sides):
        a = i * math.tau / sides
        ring.append(bm.verts.new((radius * math.cos(a), radius * math.sin(a), mid_z)))
    for i in range(sides):
        v1 = ring[i]
        v2 = ring[(i + 1) % sides]
        bm.faces.new((v1, v2, top_v))
        bm.faces.new((v2, v1, bot_v))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = loc
    obj.rotation_euler = rot
    return _finish_obj(obj, mat, smooth=False)


def add_spike_crystal(name, radius, height, sides=5, loc=(0, 0, 0), rot=(0, 0, 0), mat=None):
    """Creates a jagged single-pointed faceted crystal spike rooted at z=0."""
    bm = bmesh.new()
    base_ring = []
    mid_ring = []
    for i in range(sides):
        a = i * math.tau / sides
        r_var = radius * (0.85 + 0.25 * (i % 2))
        base_ring.append(bm.verts.new((r_var * math.cos(a), r_var * math.sin(a), 0.0)))
        mid_ring.append(bm.verts.new((r_var * 0.65 * math.cos(a + 0.12), r_var * 0.65 * math.sin(a + 0.12), height * 0.55)))
    tip = bm.verts.new((0, 0, height))
    base_c = bm.verts.new((0, 0, 0))
    for i in range(sides):
        j = (i + 1) % sides
        bm.faces.new((base_ring[i], base_ring[j], mid_ring[j], mid_ring[i]))
        bm.faces.new((mid_ring[i], mid_ring[j], tip))
        bm.faces.new((base_ring[j], base_ring[i], base_c))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = loc
    obj.rotation_euler = rot
    return _finish_obj(obj, mat, smooth=False)


def add_gear(name, outer_r, inner_r, thickness, teeth=12, loc=(0, 0, 0), rot=(0, 0, 0), mat=None):
    """Creates a solid mechanical bronze gear."""
    bm = bmesh.new()
    n = teeth * 4
    top_ring = []
    bot_ring = []
    hz = thickness * 0.5
    for i in range(n):
        a = i * math.tau / n
        r = outer_r if (i % 4 in (1, 2)) else inner_r
        top_ring.append(bm.verts.new((r * math.cos(a), r * math.sin(a), hz)))
        bot_ring.append(bm.verts.new((r * math.cos(a), r * math.sin(a), -hz)))
    tc = bm.verts.new((0, 0, hz))
    bc = bm.verts.new((0, 0, -hz))
    for i in range(n):
        j = (i + 1) % n
        bm.faces.new((bot_ring[i], bot_ring[j], top_ring[j], top_ring[i]))
        bm.faces.new((top_ring[i], top_ring[j], tc))
        bm.faces.new((bot_ring[j], bot_ring[i], bc))
    bmesh.ops.recalc_face_normals(bm, faces=bm.faces)
    mesh = bpy.data.meshes.new(name)
    bm.to_mesh(mesh)
    bm.free()
    obj = bpy.data.objects.new(name, mesh)
    bpy.context.collection.objects.link(obj)
    obj.location = loc
    obj.rotation_euler = rot
    return _finish_obj(obj, mat, smooth=False)


def set_planar_uv(obj, uv_name="UVDecal", axis="Z", bounds=None):
    """Assigns planar 0..1 UVs on a named UV layer for crisp 2D decal projection."""
    mesh = obj.data
    uv_layer = mesh.uv_layers.get(uv_name) or mesh.uv_layers.new(name=uv_name)
    mw = obj.matrix_world
    verts = mesh.vertices
    wcos = [mw @ v.co for v in verts]
    if bounds is None:
        xs = [c.x for c in wcos]
        ys = [c.y for c in wcos]
        zs = [c.z for c in wcos]
        if axis == "Z":
            u_min, u_max = min(xs), max(xs)
            v_min, v_max = min(ys), max(ys)
        elif axis == "Y":
            u_min, u_max = min(xs), max(xs)
            v_min, v_max = min(zs), max(zs)
        else:
            u_min, u_max = min(ys), max(ys)
            v_min, v_max = min(zs), max(zs)
    else:
        u_min, u_max, v_min, v_max = bounds
    du = max(u_max - u_min, 1e-6)
    dv = max(v_max - v_min, 1e-6)
    for poly in mesh.polygons:
        for li in poly.loop_indices:
            co = wcos[mesh.loops[li].vertex_index]
            if axis == "Z":
                u = (co.x - u_min) / du
                v = (co.y - v_min) / dv
            elif axis == "Y":
                u = (co.x - u_min) / du
                v = (co.z - v_min) / dv
            else:
                u = (co.y - u_min) / du
                v = (co.z - v_min) / dv
            uv_layer.data[li].uv = (u, v)


def finalize_bake_and_export(
    objs,
    out_filename,
    target_size,
    tex_size=1024,
    fit_mode="uniform",
    split_angle_deg=42.0,
    samples=16,
):
    """Joins all objects, normalizes bounds to target_size (Blender X, Y, Z),
       splits hard edges cleanly, bakes Cycles EMIT (with AO+edges+decals) to an
       embedded PNG texture, and exports a clean glTF 2.0 .glb.
       target_size = (width_X, depth_Y, height_Z) in Blender coordinates!
    """
    bpy.ops.object.select_all(action='DESELECT')
    for o in objs:
        o.select_set(True)
    bpy.context.view_layer.objects.active = objs[0]
    bpy.ops.object.transform_apply(location=True, rotation=True, scale=True)
    if len(objs) > 1:
        bpy.ops.object.join()
    obj = bpy.context.active_object
    obj.name = os.path.splitext(out_filename)[0]

    # Measure bounds and center/normalize
    mesh = obj.data
    coords = [v.co.copy() for v in mesh.vertices]
    mn = Vector((min(c.x for c in coords), min(c.y for c in coords), min(c.z for c in coords)))
    mx = Vector((max(c.x for c in coords), max(c.y for c in coords), max(c.z for c in coords)))
    center = (mn + mx) * 0.5
    size = mx - mn
    tx, ty, tz = target_size

    if fit_mode == "exact":
        sx = tx / max(size.x, 1e-6)
        sy = ty / max(size.y, 1e-6)
        sz = tz / max(size.z, 1e-6)
    else:
        # Uniform fit inside target box (preserving authored aspect ratio cleanly)
        s = min(tx / max(size.x, 1e-6), ty / max(size.y, 1e-6), tz / max(size.z, 1e-6))
        sx = sy = sz = s

    for v in mesh.vertices:
        v.co.x = (v.co.x - center.x) * sx
        v.co.y = (v.co.y - center.y) * sy
        v.co.z = (v.co.z - center.z) * sz
    mesh.update()

    # Clean outward normals + Edge Split modifier for crisp bevels & smooth cylinders
    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.mesh.normals_make_consistent(inside=False)
    bpy.ops.object.mode_set(mode='OBJECT')

    if split_angle_deg is not None:
        es = obj.modifiers.new("EdgeSplit", 'EDGE_SPLIT')
        es.use_edge_angle = True
        es.split_angle = math.radians(split_angle_deg)
        es.use_edge_sharp = True
        bpy.ops.object.modifier_apply(modifier=es.name)

    # Create primary UVMap for baking (keep UVDecal if present during bake!)
    bake_uv = mesh.uv_layers.new(name="BakeUV")
    mesh.uv_layers.active = bake_uv
    mesh.uv_layers.active_index = list(mesh.uv_layers).index(bake_uv)

    bpy.ops.object.mode_set(mode='EDIT')
    bpy.ops.mesh.select_all(action='SELECT')
    bpy.ops.uv.smart_project(angle_limit=math.radians(66.0), island_margin=0.015, scale_to_bounds=False)
    bpy.ops.object.mode_set(mode='OBJECT')

    # Prepare target bake image and attach Image Texture node to every material
    img_name = f"{obj.name}_albedo"
    img = bpy.data.images.new(img_name, width=tex_size, height=tex_size, alpha=True)
    img.colorspace_settings.name = 'sRGB'
    img.file_format = 'PNG'

    for mat in mesh.materials:
        if mat and mat.use_nodes:
            nt = mat.node_tree
            tex_node = nt.nodes.new("ShaderNodeTexImage")
            tex_node.image = img
            nt.nodes.active = tex_node

    bpy.context.scene.cycles.samples = samples
    bpy.ops.object.select_all(action='DESELECT')
    obj.select_set(True)
    bpy.context.view_layer.objects.active = obj
    bpy.ops.object.bake(type='EMIT', margin=10, use_clear=True)

    # Save baked PNG to disk so glTF exporter embeds clean PNG RGBA
    png_path = os.path.join(BAKE_TMP_DIR, f"{obj.name}_albedo.png")
    img.filepath_raw = png_path
    img.file_format = 'PNG'
    img.save()

    # Reload from saved PNG to guarantee clean PNG bytes
    baked_img = bpy.data.images.load(png_path, check_existing=False)
    baked_img.colorspace_settings.name = 'sRGB'
    baked_img.pack()

    # Remove auxiliary UV layers so TEXCOORD_0 is strictly BakeUV
    for uv in list(mesh.uv_layers):
        if uv.name != "BakeUV":
            mesh.uv_layers.remove(uv)
    mesh.uv_layers[0].name = "UVMap"
    mesh.uv_layers.active = mesh.uv_layers[0]

    # Replace all materials with 1 clean glTF Principled BSDF using ONLY baked_img
    final_mat = bpy.data.materials.new(f"{obj.name}_Mat")
    final_mat.use_nodes = True
    nt = final_mat.node_tree
    nt.nodes.clear()
    out = nt.nodes.new("ShaderNodeOutputMaterial")
    bsdf = nt.nodes.new("ShaderNodeBsdfPrincipled")
    bsdf.inputs["Roughness"].default_value = 0.85
    bsdf.inputs["Metallic"].default_value = 0.0
    tex = nt.nodes.new("ShaderNodeTexImage")
    tex.image = baked_img
    nt.links.new(tex.outputs["Color"], bsdf.inputs["Base Color"])
    nt.links.new(bsdf.outputs["BSDF"], out.inputs["Surface"])

    mesh.materials.clear()
    mesh.materials.append(final_mat)
    for p in mesh.polygons:
        p.material_index = 0

    # Export GLB
    out_path = os.path.join(ASSETS_DIR, out_filename)
    bpy.ops.export_scene.gltf(
        filepath=out_path,
        export_format='GLB',
        use_selection=True,
        export_apply=True,
        export_yup=True,
        export_normals=True,
        export_texcoords=True,
        export_materials='EXPORT',
        export_image_format='AUTO',
        export_vertex_color='NONE',
    )

    # Final verification log
    coords2 = [v.co for v in mesh.vertices]
    bx = max(c.x for c in coords2) - min(c.x for c in coords2)
    by = max(c.y for c in coords2) - min(c.y for c in coords2)
    bz = max(c.z for c in coords2) - min(c.z for c in coords2)
    print(f"[OK] {out_filename:24s} | glTF(W,H,D)=({bx:.2f},{bz:.2f},{by:.2f}) | verts={len(mesh.vertices):5d} | {os.path.getsize(out_path)//1024:4d} KB")
