// ADR-0003 / ADR-0008: Camp Monochrome backdrop pass (port of camp_monochrome.frag.glsl)

struct MonoUniforms {
    resolution: vec2<f32>,
    a_threshold: f32,
    b_threshold: f32,
    c_threshold: f32,
    d_threshold: f32,
    e_threshold: f32,
    contrast: f32,
    line_width: f32,
    alpha: f32,
    param: f32,
    input_scale: f32,
    tex_size: vec2<f32>,
    _pad: vec2<f32>,
};

@group(0) @binding(0) var<uniform> u: MonoUniforms;
@group(0) @binding(1) var u_rt_temp1: texture_2d<f32>;
@group(0) @binding(2) var u_color_curve: texture_2d<f32>;
@group(0) @binding(3) var u_sampler: sampler;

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

fn srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let raw = textureSample(u_rt_temp1, u_sampler, in.uv).rgb;
    let input_scale = select(1.0, u.input_scale, u.input_scale > 0.0);
    let raw_lum = dot(vec3<f32>(0.2126, 0.7152, 0.0722), raw) * input_scale;
    let lum = clamp(((1.0 + u.contrast) - (-u.contrast)) * raw_lum + (-u.contrast), 0.0, 1.0);

    let ta = select(0.0, 1.0, lum >= u.a_threshold);
    let tb = select(0.0, 1.0, lum >= u.b_threshold) * u.b_threshold;
    let tc = select(0.0, 1.0, lum >= u.c_threshold) * u.c_threshold;
    let td = select(0.0, 1.0, lum >= u.d_threshold) * u.d_threshold;
    let te = select(0.0, 1.0, lum >= u.e_threshold) * u.e_threshold;
    let band = clamp(max(max(ta, max(tb, tc)), max(td, te)) + 0.03, 0.0, 1.0);

    // CA_UI_CampColorCurve is stored as BC7_UNORM (sRGB-encoded ramp values).
    let curve_srgb = textureSample(u_color_curve, u_sampler, vec2<f32>(band, u.param)).rgb;

    let tex_size = max(u.tex_size, max(u.resolution, vec2<f32>(1.0)));
    let step_uv = (vec2<f32>(1.0) / tex_size) * max(u.line_width, 0.0);
    let c = max(raw, vec3<f32>(0.02));
    let n0 = max(textureSample(u_rt_temp1, u_sampler, in.uv + vec2<f32>(step_uv.x, 0.0)).rgb, vec3<f32>(0.02));
    let n1 = max(textureSample(u_rt_temp1, u_sampler, in.uv - vec2<f32>(step_uv.x, 0.0)).rgb, vec3<f32>(0.02));
    let n2 = max(textureSample(u_rt_temp1, u_sampler, in.uv + vec2<f32>(0.0, step_uv.y)).rgb, vec3<f32>(0.02));
    let n3 = max(textureSample(u_rt_temp1, u_sampler, in.uv - vec2<f32>(0.0, step_uv.y)).rgb, vec3<f32>(0.02));
    let lap = ((min(n0, vec3<f32>(0.9)) + min(n1, vec3<f32>(0.9)) + min(n2, vec3<f32>(0.9)) + min(n3, vec3<f32>(0.9))) - (min(c, vec3<f32>(0.9)) * 4.0)) * 1.5 - vec3<f32>(0.05);
    let edge = dot(vec3<f32>(0.299, 0.587, 0.114), clamp(lap, vec3<f32>(0.0), vec3<f32>(1.0)));

    let inked_lin = srgb_to_linear(clamp(curve_srgb - vec3<f32>(edge), vec3<f32>(0.0), vec3<f32>(1.0)));
    let out_lin = mix(raw, inked_lin, u.alpha);
    return vec4<f32>(max(out_lin, vec3<f32>(0.0)), 1.0);
}
