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
};

@group(0) @binding(0)
var<uniform> camera: CameraUniform;

@group(1) @binding(0)
var<uniform> entity: EntityUniform;

struct VertexInput {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
};

struct VertexOutput {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_normal: vec3<f32>,
    @location(1) color: vec4<f32>,
};

@vertex
fn vs_main(in: VertexInput) -> VertexOutput {
    var out: VertexOutput;
    let world_pos = entity.model * vec4<f32>(in.pos, 1.0);
    out.clip_pos = camera.view_proj * world_pos;
    out.world_normal = normalize((entity.model * vec4<f32>(in.normal, 0.0)).xyz);
    out.color = entity.color;
    return out;
}

@fragment
fn fs_main(in: VertexOutput) -> @location(0) vec4<f32> {
    if (camera.mode_2d == 1u) {
        return in.color;
    }

    let n = normalize(in.world_normal);
    let key_dir = normalize(vec3<f32>(0.45, 0.80, 0.50));
    let fill_dir = normalize(vec3<f32>(-0.50, 0.20, -0.60));
    let key = max(dot(n, key_dir), 0.0) * 0.72;
    let fill = max(dot(n, fill_dir), 0.0) * 0.20;
    let ambient = 0.24;
    let lit = min(ambient + key + fill, 1.0);
    return vec4<f32>(in.color.rgb * lit, in.color.a);
}
