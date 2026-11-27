// Phase 2 P2-T2: Layer::Background WaterLight caustics & P3R gradient backdrop

struct WaterLightUniforms {
    deep_bg: vec3<f32>,
    time: f32,
    grad_a: vec3<f32>,
    _pad0: f32,
    grad_b: vec3<f32>,
    _pad1: f32,
    water_light_a: vec3<f32>,
    aspect: f32,
    water_light_b: vec3<f32>,
    _pad2: f32,
};

@group(0) @binding(0) var<uniform> u: WaterLightUniforms;
@group(0) @binding(1) var u_warp0: texture_2d<f32>;
@group(0) @binding(2) var u_warp1: texture_2d<f32>;
@group(0) @binding(3) var u_caustics: texture_2d<f32>;
@group(0) @binding(4) var u_sampler: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) vid: u32) -> VsOut {
    var out: VsOut;
    let x = f32(i32(vid & 1u) * 4 - 1);
    let y = f32(i32(vid >> 1u) * 4 - 1);
    out.pos = vec4<f32>(x, y, 0.0, 1.0);
    out.uv = vec2<f32>(x * 0.5 + 0.5, 0.5 - y * 0.5);
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let diag = clamp(in.uv.x * 0.35 + in.uv.y * 0.65, 0.0, 1.0);
    let base_grad = mix(u.grad_b, u.deep_bg, smoothstep(0.0, 0.72, diag));
    let upper_bloom = mix(base_grad, u.grad_a, pow(1.0 - diag, 2.2) * 0.52);

    let scaled_uv = vec2<f32>(in.uv.x * max(u.aspect, 0.5) * 0.65, in.uv.y * 0.65);

    let flow_a = vec2<f32>(u.time * 0.021, -u.time * 0.015);
    let warp_ax = textureSample(u_warp0, u_sampler, scaled_uv + flow_a).r;
    let warp_ay = textureSample(u_warp1, u_sampler, scaled_uv - flow_a * 0.8).r;
    let uv_a = scaled_uv + vec2<f32>(warp_ax, warp_ay) * 0.09 + vec2<f32>(u.time * 0.036, u.time * 0.018);
    let caustics_a = textureSample(u_caustics, u_sampler, uv_a).r;

    let flow_b = vec2<f32>(-u.time * 0.016, u.time * 0.024);
    let warp_bx = textureSample(u_warp1, u_sampler, scaled_uv * 1.45 + flow_b).r;
    let warp_by = textureSample(u_warp0, u_sampler, scaled_uv * 1.45 - flow_b * 0.7).r;
    let uv_b = scaled_uv * 1.35 + vec2<f32>(warp_bx, warp_by) * 0.07 - vec2<f32>(u.time * 0.028, u.time * 0.022);
    let caustics_b = textureSample(u_caustics, u_sampler, uv_b).g;

    let ribbon = smoothstep(0.18, 0.88, 1.0 - abs(in.uv.y - (0.36 - in.uv.x * 0.22 + warp_ax * 0.08)) * 2.4);
    let layer_a = pow(clamp(caustics_a, 0.0, 1.0), 1.4) * (0.28 + 0.42 * ribbon);
    let layer_b = pow(clamp(caustics_b, 0.0, 1.0), 1.6) * 0.26;

    let lit = upper_bloom + u.water_light_a * layer_a + u.water_light_b * layer_b;
    return vec4<f32>(clamp(lit, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
