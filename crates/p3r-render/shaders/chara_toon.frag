#version 450

layout(set = 0, binding = 0) uniform FrameUbo {
    mat4 view_proj;
    mat4 view;
    mat4 chara_world;
    vec4 light_offset_view; // xyz, added to the direction towards the camera
    vec4 camera_pos;        // xyz, world
    vec4 viewport_and_px; // xy = viewport size, zw = backdrop offset px
} u_frame;

layout(set = 0, binding = 2) uniform sampler2D u_backdrop_tex;

layout(set = 1, binding = 0) uniform sampler2D u_color_tex;
layout(set = 1, binding = 1) uniform sampler2D u_shadow_tex;
layout(set = 1, binding = 2) uniform MaterialUbo {
    vec4 light_color;   // rgb = LightColor, w = PaintIntensity_TS
    vec4 shadow_color;  // rgb = ShadowColor, w = ShadowColorDesaturation
    vec4 fill_color;    // rgb = FillColor, w = FillColor.a
    vec4 shadow2_color; // rgb = Shadow2Color, w = BaseSoftness_TS
    vec4 toon;          // x = ToonThreshold_TS, y = ToonSoftness_TS, z = Toon2Softness_TS, w = ToonDarkness_TS
    vec4 rim_and_bg;    // rgb = RimLightColor, w = has_backdrop (>0.5)
    vec4 grad_a;        // rgb = GradationColorA, w = grad_off (>0.5)
    vec4 grad_b;        // rgb = GradationColorB, w = mode (0=CaBaOp, 1=CaRtOp, 2=CaFiOp, 3=CaEyOp)
    vec4 sphere_color;  // rgba = SphereColor
    vec4 sphere_params; // xy = SpherePos, z = SphereRadius, w = SphereHardness
    vec4 extra;         // x = has_color_tex, y = has_shadow_tex, z = cel_step_edge, w = silhouette_bg_luma
} u_mat;

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec3 v_world_norm;
layout(location = 2) in vec3 v_world_pos;

layout(location = 0) out vec4 out_color;

vec3 srgb_to_linear(vec3 c) {
    return pow(max(c, vec3(0.0)), vec3(2.2));
}

vec3 eval_backdrop_cutout(vec3 bg_lin, vec2 top_down_uv) {
    float dist_px = length((top_down_uv - u_mat.sphere_params.xy) * max(u_frame.viewport_and_px.xy, vec2(1.0)));
    float sphere_falloff = clamp(1.0 - dist_px / max(u_mat.sphere_params.z, 1.0), 0.0, 1.0);
    float sphere_weight = pow(sphere_falloff, mix(1.0, 3.0, clamp(u_mat.sphere_params.w, 0.0, 1.0))) * u_mat.sphere_color.a;

    vec3 grad_tint = mix(u_mat.grad_a.rgb, u_mat.grad_b.rgb, clamp(top_down_uv.y, 0.0, 1.0));
    float grad_strength = u_mat.grad_a.w > 0.5 ? 0.0 : 0.16;

    vec3 flat_cutout = mix(bg_lin, bg_lin * mix(vec3(1.0), grad_tint * 1.2, 0.85), grad_strength);
    flat_cutout += u_mat.sphere_color.rgb * sphere_weight * 0.06;
    return clamp(flat_cutout, 0.0, 1.0);
}

void main() {
    vec4 tex_sample = u_mat.extra.x > 0.5 ? texture(u_color_tex, v_uv) : vec4(1.0);

    vec2 screen_uv = clamp(
        (gl_FragCoord.xy + u_frame.viewport_and_px.zw) / max(u_frame.viewport_and_px.xy, vec2(1.0)),
        vec2(0.0),
        vec2(1.0)
    );
    vec3 fallback_bg = srgb_to_linear(vec3(0.02, 0.08, 0.34) * max(u_mat.extra.w, 1.0));
    vec3 bg_lin = u_mat.rim_and_bg.w > 0.5
        ? srgb_to_linear(texture(u_backdrop_tex, screen_uv).rgb)
        : fallback_bg;

    float mode = u_mat.grad_b.w;

    // 1: CaRtOp backdrop cutout (hair/jacket silhouette)
    if (mode > 0.5 && mode < 1.5) {
        out_color = vec4(eval_backdrop_cutout(bg_lin, screen_uv), 1.0);
        return;
    }

    // 2: CaFiOp unlit flat fill
    if (mode > 1.5 && mode < 2.5) {
        vec3 flat_fill = u_mat.extra.x > 0.5 ? tex_sample.rgb * u_mat.fill_color.rgb : u_mat.fill_color.rgb;
        out_color = vec4(clamp(flat_fill, 0.0, 1.0), 1.0);
        return;
    }

    // 3: CaEyOp crisp unbleached iris
    if (mode > 2.5 && mode < 3.5) {
        out_color = vec4(clamp(tex_sample.rgb, 0.0, 1.0), 1.0);
        return;
    }

    // 0: MB_CH_CaBaOp. The light sits at the camera, moved per screen. The alpha of ColorTex is a shade map painted by
    // hand: 0 is always shadow (nose, lips, eye sockets), 1 always light, between them the light decides.
    vec3 to_camera = normalize(u_frame.camera_pos.xyz - v_world_pos);
    vec3 light = normalize(to_camera + transpose(mat3(u_frame.view)) * u_frame.light_offset_view.xyz);
    float half_lambert = (dot(normalize(v_world_norm), light) + 1.0) * 0.5;
    float painted = clamp(tex_sample.a * 2.0, 0.0, 1.0);
    float shade = clamp(1.0 - clamp((1.01 - tex_sample.a) * 2.0, 0.0, 1.0) + half_lambert * painted, 0.0, 1.0);

    float offset = u_mat.toon.x + shade;
    float ramp = clamp((offset - u_mat.toon.w) / max(u_mat.toon.y, 0.0001), 0.0, 1.0);
    float banded = max(max(ramp, offset), u_mat.toon.w - u_mat.shadow2_color.w);
    float paint = u_mat.light_color.w * (painted - 1.0) + 1.0;
    float lit = clamp(paint * min(banded, paint), 0.0, 1.0);
    float past_shadow2 = clamp((offset + u_mat.toon.z) / max(u_mat.toon.z, 0.0001), 0.0, 1.0);

    float sh_luma = dot(u_mat.shadow_color.rgb, vec3(0.299, 0.587, 0.114));
    vec3 shadow = mix(u_mat.shadow_color.rgb, vec3(sh_luma), clamp(u_mat.shadow_color.w, 0.0, 1.0));
    vec3 shadow_tex = u_mat.extra.y > 0.5 ? texture(u_shadow_tex, v_uv).rgb : tex_sample.rgb;
    vec3 col = mix(shadow_tex * u_mat.shadow2_color.rgb,
                   mix(shadow_tex * shadow, tex_sample.rgb * u_mat.light_color.rgb, lit),
                   past_shadow2);
    out_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
