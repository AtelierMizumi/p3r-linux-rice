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
    vec4 face; // x = which face from the top, y = how many, z = how far white has run over it, w = how far it is out again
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
                        // 4 = broken glass, 5 = tarot card, 6 = Persona, which has slots of its own: `persona`,
                        // 7 = front of the tarot card: sphere_color is its place in the sheet)
    vec4 sphere_color;  // rgba = SphereColor
    vec4 sphere_params; // xy = SpherePos, z = SphereRadius, w = SphereHardness
    vec4 extra;         // x = has_color_tex, y = has_shadow_tex, z = cel_step_edge, w = silhouette_bg_luma
} u_mat;
layout(set = 1, binding = 3) uniform sampler2D u_mask_tex; // Persona: MaskTex_A

layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec3 v_world_norm;
layout(location = 2) in vec3 v_world_pos;
layout(location = 3) in vec3 v_local_pos;
layout(location = 4) in float v_line;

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

// Fitted, not read from the game: how bright its camera takes a Persona. Yellow, red, black and white of three of them on
// the footage of the list.
const float EXPOSURE = 1.7;

float half_lambert(vec3 a, vec3 b) {
    return (dot(a, b) + 1.0) * 0.5;
}

// The film curve of Unreal 4 (FilmToneMap with its default settings), without the gamut and blue corrections: the camera the
// game films its menu figures with (BP_Camp_Scene_Capture) turns those off, and the footage of the list agrees.
float film(float v) {
    const float LOW = -0.390277, MID = 0.901641, HIGH = -0.606186; // where the foot ends, the middle lies and the shoulder begins
    float x = log(max(v, 1e-10)) / log(10.0);
    float line = 0.88 * (x + MID);
    float foot = x < LOW ? 0.9 / (1.0 + exp(-2.0 * 0.88 / 0.45 * (x - LOW))) : line;
    float shoulder = x > HIGH ? 1.04 - 1.56 / (1.0 + exp(2.0 * 0.88 / 0.78 * (x - HIGH))) : line;
    float t = 1.0 - clamp((x - LOW) / (HIGH - LOW), 0.0, 1.0);
    return mix(foot, shoulder, t * t * (3.0 - 2.0 * t));
}

vec3 unreal_film(vec3 c) {
    const vec3 LUMA = vec3(0.272229, 0.674082, 0.053690);
    c = mat3(0.613094, 0.070196, 0.020616, 0.339520, 0.916357, 0.109570, 0.047378, 0.013453, 0.869815) * c;
    c = mat3(0.695452, 0.044795, -0.005526, 0.140679, 0.859671, 0.004025, 0.163869, 0.095534, 1.001501) * c;

    // The red and the glow of the ACES reference.
    float high = max(c.r, max(c.g, c.b)), low = min(c.r, min(c.g, c.b));
    float sat = (max(high, 1e-10) - max(low, 1e-10)) / max(high, 1e-2);
    float yc = (c.r + c.g + c.b + 1.75 * sqrt(max(c.b * (c.b - c.g) + c.g * (c.g - c.r) + c.r * (c.r - c.b), 0.0))) / 3.0;
    float x = (sat - 0.4) / 0.2, k = max(1.0 - abs(0.5 * x), 0.0);
    float glow = 0.025 * (1.0 + sign(x) * (1.0 - k * k));
    c *= 1.0 + (yc <= 0.16 / 3.0 ? glow : yc >= 0.16 ? 0.0 : glow * (0.08 / yc - 0.5));
    float hue = high - low < 1e-6 ? 0.0 : degrees(atan(sqrt(3.0) * (c.g - c.b), 2.0 * c.r - c.g - c.b));
    float red = smoothstep(0.0, 1.0, 1.0 - abs(2.0 * hue / 135.0));
    c.r += red * red * sat * (0.03 - c.r) * 0.18;

    c = max(mat3(1.451439, -0.076554, 0.008316, -0.236511, 1.176230, -0.006032, -0.214929, -0.099676, 0.997716) * c, 0.0);
    c = mix(vec3(dot(c, LUMA)), c, 0.96);
    c = vec3(film(c.r), film(c.g), film(c.b));
    c = max(mix(vec3(dot(c, LUMA)), c, 0.93), 0.0);
    return max(mat3(1.705062, -0.130260, -0.024003, -0.621788, 1.140802, -0.128969, -0.083255, -0.010549, 1.152971) * c, 0.0);
}

// How the game turns a strength into a soft edge with a hard core: threshold and softness of both.
float edge(float v, vec2 soft, vec2 core) {
    v = clamp((v - soft.x) / soft.y, 0.0, 1.0);
    return max(clamp((v - core.x) / core.y, 0.0, 1.0), v);
}

// MB_CH_SiBaMkPs, read from the pixel shader of the game; the numbers are those of the material as its uniform expressions
// work them out. Left out is what only the summoning in a battle uses. Slots: toon = towards the light, light_color,
// shadow_color, fill_color = HiLightColor (w = RimHiLightBias), shadow2_color = RimLightColor, sphere_color and
// sphere_params = middle and half size of its box in the world.
vec3 persona(vec4 tex) {
    const vec3 LUMA = vec3(0.3, 0.59, 0.11);
    vec3 n = normalize(v_world_norm);
    vec3 v = normalize(u_frame.camera_pos.xyz - v_world_pos);
    vec3 l = normalize(u_mat.toon.xyz);
    vec4 mask = texture(u_mask_tex, v_uv);
    float painted = clamp(tex.a * 2.0, 0.0, 1.0);
    float bright = 1.0 - clamp((1.01 - tex.a) * 2.0, 0.0, 1.0);

    // The normals lean towards those of a ball around the whole figure, so that the shade lies in large calm shapes.
    vec3 size = u_mat.sphere_params.xyz / max(max(u_mat.sphere_params.x, u_mat.sphere_params.y), max(u_mat.sphere_params.z, 1e-4));
    vec3 out_dir = (v_world_pos - u_mat.sphere_color.xyz) * (1.0 - clamp(size * size - 0.3, 0.0, 1.0));
    out_dir /= max(length(out_dir), 1e-5);
    out_dir.y += 0.375 * (abs(out_dir.y) - out_dir.y);
    vec3 soft_n = normalize(mix(n, out_dir / max(length(out_dir), 1e-5), 0.3));

    // The ink line, as wide as the green of the vertex colours says. The game cuts it hard.
    vec2 side = abs((mat3(u_frame.view) * n).xy);
    float d = (1.0 - 0.1 * min(side.x, side.y)) * clamp(dot(n, v) + 0.5, 0.0, 1.0) - 0.45 * v_line;
    float open = clamp(d / max(fwidth(d), 1e-5) + 0.5, 0.0, 1.0);

    float sun = clamp(half_lambert(l, soft_n) * painted + bright, 0.0, 1.0);
    float tone = sun - 0.1;
    float lit = min(max(max(clamp((tone - 0.2) / 0.1, 0.0, 1.0), tone), 0.1), painted) * painted * open;
    vec3 shade = texture(u_shadow_tex, v_uv).rgb * u_mat.shadow_color.rgb;
    vec3 col = tex.rgb * mix(shade, u_mat.light_color.rgb, lit);
    col *= mix(0.2, 1.0, open);

    float wide = 1.0 + 0.7 * min(bright, 0.5);
    float high = (wide - dot(normalize(u_mat.fill_color.w * l + v), n)) * clamp(sun * 1.3, 0.0, 1.0) * mask.r;
    high = 0.7 * edge(high, vec2(0.55, 1.5), vec2(0.1, 0.075));
    float gloss = 1.0 - clamp((1.01 - mask.g) * 2.0, 0.0, 1.0);
    gloss += 0.5 * pow(half_lambert(normalize(l + v), soft_n), 4.0) * clamp((mask.g - 0.01) * 2.0, 0.0, 1.0);
    gloss = 0.7 * mask.b * edge(clamp(gloss, 0.0, 1.0), vec2(0.35, 1.0), vec2(0.25, 0.1));
    vec3 high_color = (mix(col, vec3(dot(col, LUMA)), -2.0) + u_mat.fill_color.rgb) * u_mat.fill_color.rgb;

    float rim = (wide - dot(normalize(0.35 * l + v), n)) * mask.r * (1.0 - 0.3 * (1.0 - painted));
    rim = 0.7 * edge(rim, vec2(0.9, 1.0), vec2(0.1, 0.05));
    vec3 glow = col * clamp(bright - 0.5, 0.0, 1.0) * 2.0;
    return max(col + (max(high, gloss) * high_color + rim * u_mat.shadow2_color.rgb + glow) * open, 0.0);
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
        vec2 half_px = 0.5 / vec2(textureSize(u_shadow_tex, 0).x, float(textureSize(u_shadow_tex, 0).y) / u_frame.face.y);
        q = clamp(q, half_px, 1.0 - half_px);
        vec3 face = srgb_to_linear(textureLod(u_shadow_tex, vec2(q.x, (q.y + u_frame.face.x) / u_frame.face.y), 0.0).rgb);
        // Both edges run from right to left and are soft over a third of the glass.
        float covered = clamp((q.x - 1.0 + u_frame.face.z * 1.35) / 0.35, 0.0, 1.0);
        float out_again = clamp((q.x - 1.0 + u_frame.face.w * 1.35) / 0.35, 0.0, 1.0);
        out_color = vec4(mix(face, vec3(1.0), covered * (1.0 - out_again)), 1.0);
        return;
    }

    // 5: the back of the tarot card, as dark as the game shows it (fitted to the footage).
    if (mode > 4.5 && mode < 5.5) {
        out_color = vec4(clamp(pow(tex_sample.rgb, vec3(1.5)) * vec3(1.4, 1.5, 1.6), 0.0, 1.0), 1.0);
        return;
    }

    // 7: the front of the card, one picture of a sheet. Its tone is that of the game's own material, as for the back.
    if (mode > 6.5) {
        vec2 at = vec2((v_uv.x - u_mat.sphere_params.x) / (u_mat.sphere_params.y - u_mat.sphere_params.x), v_uv.y);
        vec3 front = texture(u_color_tex, u_mat.sphere_color.xy + clamp(at, 0.004, 0.996) * u_mat.sphere_color.zw).rgb;
        out_color = vec4(pow(front, vec3(2.0)), 1.0);
        return;
    }

    // 6: a Persona on its page.
    if (mode > 5.5) {
        out_color = vec4(clamp(unreal_film(EXPOSURE * persona(tex_sample)), 0.0, 1.0), 1.0);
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
        // The colour of the material is what the screen shows, not light: the evoker is (86,105,145) in the asset and
        // (85,103,143) in the footage.
        vec3 flat_fill = srgb_to_linear(clamp(u_mat.fill_color.rgb, 0.0, 1.0));
        if (u_mat.extra.x > 0.5) {
            flat_fill *= tex_sample.rgb;
        }
        out_color = vec4(flat_fill, 1.0);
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
    float towards = half_lambert(normalize(v_world_norm), light);
    float painted = clamp(tex_sample.a * 2.0, 0.0, 1.0);
    float shade = clamp(1.0 - clamp((1.01 - tex_sample.a) * 2.0, 0.0, 1.0) + towards * painted, 0.0, 1.0);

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
