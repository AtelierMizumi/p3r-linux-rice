// ADR-0008: Flat graphic Camp character shader (CaRtOp, CaBaOp, CaFiOp, CaEyOp)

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

struct MaterialUniforms {
    light_color: vec3<f32>,
    mat_kind: u32,
    shadow_color: vec3<f32>,
    has_color_tex: u32,
    fill_color: vec3<f32>,
    toon_threshold: f32,
    shadow_desaturation: f32,
    paint_intensity: f32,
    _pad0: f32,
    _pad1: f32,
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> bones: array<mat4x4<f32>>;
@group(0) @binding(2) var u_backdrop_tex: texture_2d<f32>;
@group(0) @binding(3) var u_sampler: sampler;

@group(1) @binding(0) var<uniform> mat: MaterialUniforms;
@group(1) @binding(1) var u_color_tex: texture_2d<f32>;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) joints: vec4<u32>,
    @location(4) weights: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) world_normal: vec3<f32>,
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
    let world_norm = normalize(skin_rot * in.normal);

    var out: VsOut;
    out.clip_pos = frame.view_proj * world_pos;
    out.uv = in.uv;
    out.world_normal = world_norm;
    return out;
}

fn eval_backdrop_cutout(bg_lin: vec3<f32>, screen_uv: vec2<f32>) -> vec3<f32> {
    let dist_px = length((screen_uv - frame.sphere_pos) * max(frame.viewport_size, vec2<f32>(1.0)));
    let sphere_falloff = clamp(1.0 - dist_px / max(frame.sphere_radius, 1.0), 0.0, 1.0);
    let sphere_weight = pow(sphere_falloff, mix(1.0, 3.0, clamp(frame.sphere_hardness, 0.0, 1.0))) * frame.sphere_color.a;

    let grad_tint = mix(frame.grad_color_a, frame.grad_color_b, clamp(screen_uv.y, 0.0, 1.0));
    let grad_strength = select(0.16, 0.0, frame.grad_off > 0.5);

    var flat_cutout = mix(bg_lin, bg_lin * mix(vec3<f32>(1.0), grad_tint * 1.2, 0.85), grad_strength);
    flat_cutout += frame.sphere_color.rgb * sphere_weight * 0.06;
    return clamp(flat_cutout, vec3<f32>(0.0), vec3<f32>(1.0));
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let screen_uv = clamp(in.clip_pos.xy / max(frame.viewport_size, vec2<f32>(1.0)), vec2<f32>(0.0), vec2<f32>(1.0));

    // CaRtOp (kind == 0): ScreenAlignedUVs projection with zero Fresnel and zero N.L shading.
    if mat.mat_kind == 0u {
        let bg_lin = textureSample(u_backdrop_tex, u_sampler, screen_uv).rgb;
        return vec4<f32>(eval_backdrop_cutout(bg_lin, screen_uv), 1.0);
    }

    let tex_sample = select(vec4<f32>(1.0), textureSample(u_color_tex, u_sampler, in.uv), mat.has_color_tex != 0u);

    // CaFiOp (kind == 2): 100% unlit flat FillColor.
    if mat.mat_kind == 2u {
        let flat_fill = select(mat.fill_color, tex_sample.rgb * mat.fill_color, mat.has_color_tex != 0u);
        return vec4<f32>(clamp(flat_fill, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }

    // CaEyOp (kind == 3): preserve full iris saturation.
    if mat.mat_kind == 3u {
        return vec4<f32>(clamp(tex_sample.rgb, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }

    // CaBaOp (kind == 1): hard-stepped 2-tone cel + ShadowColorDesaturation, zero Fresnel.
    let normal_dir = normalize(in.world_normal);
    let light_dir = normalize(frame.light_dir);
    let ndotl = dot(normal_dir, light_dir);
    let crisp_band = smoothstep(
        mat.toon_threshold - frame.cel_step_edge,
        mat.toon_threshold + frame.cel_step_edge,
        ndotl,
    );

    let sh_luma = dot(mat.shadow_color, vec3<f32>(0.299, 0.587, 0.114));
    let desat_shadow = mix(mat.shadow_color, vec3<f32>(sh_luma), clamp(mat.shadow_desaturation, 0.0, 1.0));
    let lit_sample = tex_sample.rgb * mat.light_color;
    let shadow_sample = tex_sample.rgb * desat_shadow;
    let base_color = mix(shadow_sample, lit_sample, crisp_band);
    let tinted = mix(base_color, base_color * frame.env_fill_color, mat.paint_intensity * frame.paint_blend);
    return vec4<f32>(clamp(tinted, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
}
