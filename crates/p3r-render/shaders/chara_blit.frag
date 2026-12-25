#version 450

layout(set = 0, binding = 0) uniform sampler2D u_chara_tex;
layout(set = 0, binding = 1) uniform sampler2D u_hero_mask;

layout(push_constant) uniform BlitPush {
    vec2 viewport_size;
    vec2 shadow_offset_px;
    vec4 shadow_color_opacity; // rgb = linear color, a = opacity
    float clip_top_x;
    float clip_bot_x;
    float clip_feather;
    float mask_strength; // < 0 disables HeroGaussMask
    float silhouette; // 1 = the flat dark figure of the Item screen
} p;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

float eval_clip_and_mask(vec2 uv) {
    float clip_edge = mix(p.clip_top_x, p.clip_bot_x, uv.y);
    float clip_mask = (p.clip_top_x >= 1.0 && p.clip_bot_x >= 1.0)
        ? 1.0
        : (1.0 - smoothstep(clip_edge - max(p.clip_feather, 0.0001), clip_edge, uv.x));
    float hero_fade = p.mask_strength > 0.0
        ? clamp(1.0 - texture(u_hero_mask, uv).a * p.mask_strength, 0.0, 1.0)
        : 1.0;
    return clip_mask * hero_fade;
}

void main() {
    vec4 chara = texture(u_chara_tex, v_uv);
    // RT_HeroResolved is MSAA-resolved over a [0, 0, 0, 0] clear, so chara.rgb is premultiplied by chara.a.
    // Recover straight RGB before UiPass Blend::Alpha composites RT_HeroFinal onto RT_BackdropFinal.
    vec3 straight_rgb = chara.a > 0.0001 ? clamp(chara.rgb / chara.a, 0.0, 1.0) : vec3(0.0);
    float main_a = clamp(chara.a * eval_clip_and_mask(v_uv), 0.0, 1.0);

    vec3 lin_rgb = straight_rgb;
    float out_a = main_a;

    if (p.shadow_color_opacity.a > 0.0) {
        vec2 sh_uv = v_uv - (p.shadow_offset_px / max(p.viewport_size, vec2(1.0)));
        float in_bounds = step(0.0, sh_uv.x) * step(sh_uv.x, 1.0) * step(0.0, sh_uv.y) * step(sh_uv.y, 1.0);
        vec2 clamped_uv = clamp(sh_uv, vec2(0.0), vec2(1.0));
        float sh_sample_a = in_bounds > 0.5 ? texture(u_chara_tex, clamped_uv).a : 0.0;
        float sh_a = clamp(sh_sample_a * p.shadow_color_opacity.a * eval_clip_and_mask(clamped_uv) * in_bounds, 0.0, 1.0);

        out_a = main_a + sh_a * (1.0 - main_a);
        lin_rgb = out_a > 0.0001
            ? (straight_rgb * main_a + p.shadow_color_opacity.rgb * sh_a * (1.0 - main_a)) / out_a
            : vec3(0.0);
    }

    vec3 srgb_rgb = pow(max(lin_rgb, vec3(0.0)), vec3(1.0 / 2.2));
    if (p.silhouette > 0.0) {
        // Footage frame 790, sRGB: skin (14,75,137) near the top and (10,60,124) lower down, hair (8,46,115).
        float lum = dot(srgb_rgb, vec3(0.299, 0.587, 0.114));
        float down = smoothstep(0.2, 1.0, v_uv.y);
        vec3 skin = mix(vec3(0.055, 0.298, 0.541), vec3(0.016, 0.145, 0.430), down);
        vec3 hair = mix(vec3(0.031, 0.180, 0.451), vec3(0.000, 0.060, 0.330), down);
        srgb_rgb = mix(srgb_rgb, mix(hair, skin, smoothstep(0.55, 0.95, lum)), p.silhouette);
    }
    out_color = vec4(srgb_rgb, out_a);
}
