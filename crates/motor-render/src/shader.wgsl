struct CameraUniform {
    view_proj: mat4x4<f32>,
    mode_2d: u32,
    _pad0: u32,
    _pad1: u32,
    _pad2: u32,
};

struct EntityUniform {
    model: mat4x4<f32>,
    color: vec4<f32>,
    // Sprite frame: u0, v0, du, dv (negative du mirrors the image).
    uv_rect: vec4<f32>,
    // x: 1 = draw the sprite texture, y: highlight amount (mix towards white),
    // zw: tile repeats across the quad (0 = stretch the frame once).
    flags: vec4<f32>,
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(1) @binding(0)
var<uniform> entity: EntityUniform;

@group(2) @binding(0)
var sprite_tex: texture_2d<f32>;
@group(2) @binding(1)
var sprite_sampler: sampler;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world_pos = entity.model * vec4<f32>(in.pos, 1.0);
    out.clip_pos = camera.view_proj * world_pos;
    out.world_normal = normalize((entity.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.color = entity.color;
    out.uv = in.uv;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    // Sampled unconditionally (uniform control flow); untextured draws bind a white texel.
    let tiled = entity.flags.z > 0.0;
    let local = select(in.uv, fract(in.uv * entity.flags.zw), tiled);
    let uv = entity.uv_rect.xy + local * entity.uv_rect.zw;
    let texel = textureSample(sprite_tex, sprite_sampler, uv);

    var rgb: vec3<f32>;
    var alpha: f32;
    if (entity.flags.x > 0.5) {
        // Sprites are unlit; transparent pixels are cut out so draw order never matters.
        if (texel.a < 0.5) {
            discard;
        }
        rgb = texel.rgb;
        alpha = 1.0;
    } else if (camera.mode_2d == 1u) {
        rgb = in.color.rgb * texel.rgb;
        alpha = in.color.a * texel.a;
    } else {
        let n = normalize(in.world_normal);
        let key_dir = normalize(vec3<f32>(0.45, 0.80, 0.50));
        let fill_dir = normalize(vec3<f32>(-0.50, 0.20, -0.60));
        let key = max(dot(n, key_dir), 0.0) * 0.72;
        let fill = max(dot(n, fill_dir), 0.0) * 0.20;
        let ambient = 0.24;
        let lit = min(ambient + key + fill, 1.0);
        // Untextured shapes bind a white texel; models multiply their base color texture.
        rgb = in.color.rgb * texel.rgb * lit;
        alpha = in.color.a * texel.a;
    }
    rgb = mix(rgb, vec3<f32>(1.0, 1.0, 1.0), entity.flags.y);
    return vec4<f32>(rgb, alpha);
}
