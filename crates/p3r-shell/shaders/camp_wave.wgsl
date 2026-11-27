// ADR-0003: Camp Wave & Caustics ribbon overlay (port of camp_wave.frag.glsl)

struct WaveUniforms {
    color: vec4<f32>,
    tint_color: vec4<f32>,
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    scale_width: f32,
    scale_height: f32,
    wave_speed: f32,
    reflected_light_speed: f32,
    time: f32,
    _pad0: f32,
    _pad1: f32,
    _pad2: f32,
};

@group(0) @binding(0) var<uniform> u: WaveUniforms;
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
    let warp_uv = in.uv + vec2<f32>(u.time * u.wave_speed, u.time * u.wave_speed);
    let warp_x = textureSample(u_warp0, u_sampler, warp_uv).r;
    let warp_y = textureSample(u_warp1, u_sampler, warp_uv).r;

    var warped_uv: vec2<f32>;
    warped_uv.x = (u.scale_width * ((u.u0 * warp_x) + in.uv.x)) + u.u1;
    warped_uv.y = ((u.v0 * warp_y) + in.uv.y) * u.scale_height + u.v1;

    let caustic_uv = warped_uv + vec2<f32>(u.time * u.reflected_light_speed, u.time * u.reflected_light_speed);
    let caustics = textureSample(u_caustics, u_sampler, caustic_uv).rgb;
    let mixed = mix(caustics, u.color.rgb, u.color.a);

    let out_rgb = max(mixed, vec3<f32>(0.0)) * u.tint_color.rgb;
    return vec4<f32>(out_rgb * u.tint_color.a, u.tint_color.a);
}
