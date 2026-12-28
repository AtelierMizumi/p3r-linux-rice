#version 450

layout(set = 0, binding = 0) uniform FrameUbo {
    mat4 view_proj;
    mat4 view;
    mat4 chara_world;
    vec4 light_offset_view; // xyz, added to the direction towards the camera
    vec4 camera_pos;        // xyz, world
    vec4 viewport_and_px; // xy = viewport size, zw = backdrop offset px
    // The glass inside his hair and clothes, `ShardWindow` in camp_light.rs.
    vec4 glass_rows[4];
    vec4 glass_pieces;
    vec4 glass_page;
    vec4 glass_gradient;
} u_frame;

layout(set = 0, binding = 2) uniform sampler2D u_backdrop_tex;
layout(set = 0, binding = 3) uniform sampler2D u_glass; // `shard_sheet` in camp_light.rs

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
    vec4 grad_b;        // rgb = GradationColorB, w = mode (0=CaBaOp, 1=CaRtOp, 2=CaFiOp, 3=CaEyOp,
                        // 4 = broken glass, 5 = tarot card, 6 = Persona)
    vec4 sphere_color;  // rgba = SphereColor
    vec4 sphere_params; // xy = SpherePos, z = SphereRadius, w = SphereHardness
    vec4 extra;         // x = has_color_tex, y = has_shadow_tex, z = cel_step_edge, w = silhouette_bg_luma
} u_mat;

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec3 v_world_norm;
layout(location = 2) in vec3 v_world_pos;
layout(location = 3) in vec3 v_local_pos;

layout(location = 0) out vec4 out_color;

vec3 srgb_to_linear(vec3 c) {
    return pow(max(c, vec3(0.0)), vec3(2.2));
}

// The rule of glass.frag on a colour as the screen has it.
vec3 through_glass(vec3 col, vec2 at) {
    ivec2 size = ivec2(textureSize(u_glass, 0).x, (textureSize(u_glass, 0).y - 2) / 2);
    int curve_row = size.y * 2 + 1;
    vec2 page = at * u_frame.glass_page.xy + u_frame.glass_page.zw;
    for (int i = 0; i < 4; i++) {
        int wanted = int(u_frame.glass_pieces[i] + 0.5);
        if (wanted == 0) continue;
        vec4 r = u_frame.glass_rows[i];
        vec2 q = vec2(page.x * 16.0 / 9.0 - 8.0 / 9.0, page.y - 0.5) + r.xy;
        vec2 uv = vec2(q.x * r.z - q.y * r.w, q.x * r.w + q.y * r.z) + 0.5;
        if (any(lessThan(uv, vec2(0.0))) || any(greaterThanEqual(uv, vec2(1.0)))) continue;
        int piece = int(texelFetch(u_glass, ivec2(uv * vec2(size)) + ivec2(0, size.y), 0)[i] * 255.0 + 0.5);
        if (piece == 0 || (wanted >> (piece - 1) & 1) == 0) continue;
        vec2 px = min(uv * vec2(size), vec2(size) - 0.5);
        float m = textureLod(u_glass, px / vec2(textureSize(u_glass, 0)), 0.0)[i];
        float weight = m * m;
        float x = (page.x * u_frame.glass_gradient.x + 0.1 * weight) * 64.0 - 0.5 + 64.0;
        int c0 = int(floor(x));
        vec4 c = mix(texelFetch(u_glass, ivec2(c0 % 64, curve_row), 0), texelFetch(u_glass, ivec2((c0 + 1) % 64, curve_row), 0), fract(x));
        vec3 d = (c.rgb - 0.5) * 2.0 * c.a * weight;
        col = min(col * (1.0 - abs(d)) + max(d, 0.0), 1.0);
    }
    return col;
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

    // 4: Status only. The game paints the protagonist's other face into the broken glass under his hand at run time.
    // The picture is laid on the polygon itself, so it follows the hand. The two rows were fitted to where the game's
    // frame has it (1:1 at 1080p, turned 3.7 degrees). The picture sits in the shadow slot.
    if (mode > 3.5 && mode < 4.5) {
        vec3 p = vec3(v_local_pos.x, v_local_pos.z, 1.0);
        vec2 q = vec2(dot(p, vec3(-4.097, 5.889, 0.387)), dot(p, vec3(10.647, 8.195, 0.513)));
        // The game shows this picture darker than it is stored: its skin (209,217,243) reads (159,175,224) on screen
        // and its grey hair black, which is the stored colour taken to linear light once more.
        out_color = vec4(srgb_to_linear(texture(u_shadow_tex, clamp(q, 0.0, 1.0)).rgb), 1.0);
        return;
    }

    // 5: the back of the tarot card, as dark as the game shows it (fitted to the footage).
    if (mode > 4.5 && mode < 5.5) {
        out_color = vec4(clamp(pow(tex_sample.rgb, vec3(1.5)) * vec3(1.4, 1.5, 1.6), 0.0, 1.0), 1.0);
        return;
    }

    // 6: a Persona on its page. Measured in the footage as light on the colours of its texture: a cool light from the front
    // and above, a blue shade under it, and a second light behind the left shoulder in the HiLightColor of
    // PersonaListLayoutDataAsset, which only catches the edge.
    if (mode > 5.5) {
        vec3 n = normalize(mat3(u_frame.view) * v_world_norm);
        float front = smoothstep(0.42, 0.66, dot(n, normalize(vec3(-0.35, 0.60, 0.72))));
        float behind = smoothstep(0.38, 0.55, dot(n, normalize(vec3(-0.70, 0.66, -0.28))));
        // What is dark in the texture is nearly black on the game's screen.
        vec3 tex = tex_sample.rgb * mix(0.45, 1.0, smoothstep(0.0, 0.2, dot(tex_sample.rgb, vec3(0.2126, 0.7152, 0.0722))));
        vec3 col = tex * mix(vec3(0.32, 0.30, 0.64), vec3(1.50, 1.65, 2.20), front);
        out_color = vec4(clamp(col + vec3(0.8, 1.3, 2.0) * 0.75 * behind, 0.0, 1.0), 1.0);
        return;
    }

    // 1: CaRtOp backdrop cutout (hair/jacket silhouette)
    if (mode > 0.5 && mode < 1.5) {
        vec3 seen = pow(eval_backdrop_cutout(bg_lin, screen_uv), vec3(1.0 / 2.2));
        out_color = vec4(srgb_to_linear(through_glass(seen, screen_uv)), 1.0);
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
