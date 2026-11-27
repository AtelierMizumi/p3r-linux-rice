// ADR-0008: OlOpCamp BackSide extruded silhouette outline (u_outline_sign = +1.0)

struct FrameUniforms {
    view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    viewport_size: vec2<f32>,
    grad_off: f32,
    cel_step_edge: f32,
    light_dir: vec3<f32>,
    paint_blend: f32,
    grad_color_a: vec3<f32>,
    _pad0: f32,
    grad_color_b: vec3<f32>,
    _pad1: f32,
    env_fill_color: vec3<f32>,
    _pad2: f32,
    sphere_color: vec4<f32>,
    sphere_pos: vec2<f32>,
    sphere_radius: f32,
    sphere_hardness: f32,
};

struct OutlineUniforms {
    line_color: vec3<f32>,
    line_width_near: f32,
    line_width_far: f32,
    outline_sign: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4<f32>>;

@group(1) @binding(0) var<uniform> ol: OutlineUniforms;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
};

@vertex
fn vs_main(in: VsIn) -> VsOut {
    let skin_mat = bones[in.joints.x] * in.weights.x
                 + bones[in.joints.y] * in.weights.y
                 + bones[in.joints.z] * in.weights.z
                 + bones[in.joints.w] * in.weights.w;

    let world_pos = skin_mat * vec4<f32>(in.position, 1.0);
    let skin_rot = mat3x3<f32>(
        skin_mat[0].xyz,
        skin_mat[1].xyz,
        skin_mat[2].xyz,
    );
    let raw_norm = skin_rot * in.normal;
    let safe_norm = select(vec3<f32>(0.0), normalize(raw_norm), dot(raw_norm, raw_norm) > 1e-8);

    let mv_pos = frame.view * world_pos;
    let view_depth = max(0.1, -mv_pos.z);
    let dist_lerp = clamp(view_depth * 0.127324, 0.0, 1.0);
    let world_width = mix(ol.line_width_near, ol.line_width_far, dist_lerp);

    let extruded = world_pos.xyz + safe_norm * (world_width * ol.outline_sign);

    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(extruded, 1.0);
    return out;
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    let col = mix(ol.line_color * 0.08, vec3<f32>(0.004, 0.010, 0.036), 0.5);
    return vec4<f32>(col, 1.0);
}
