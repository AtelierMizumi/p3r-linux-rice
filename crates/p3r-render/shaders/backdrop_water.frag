#version 450
// Composes animated P3R Camp water wave distortion, shimmering surface caustics, depth gradient, and
// the sunlight of the game over the picture behind the menu.
layout(set = 0, binding = 0) uniform sampler2D u_Picture; // see backdrop_mono.frag
layout(set = 0, binding = 1) uniform sampler2D u_WaveWarp0;
layout(set = 0, binding = 2) uniform sampler2D u_WaveWarp1;
layout(set = 0, binding = 3) uniform sampler2D u_Caustics;
layout(set = 0, binding = 4) uniform sampler2D u_WaterLight; // flipbook, see camp_light.rs

layout(push_constant) uniform WaterParams {
    vec2 resolution;
    float time;
    float picture; // how strongly the picture shows, 0 to 1; above 1 its tones lie further apart than in the game
    float caustics_intensity;
    float light;
    float surface;
    float light_shape;
} p;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

void main() {
    float aspect = p.resolution.x / max(p.resolution.y, 1.0);
    vec2 uv = v_uv;

    // Gentle submerged wave refraction of the picture.
    vec2 warpUv = vec2(uv.x * aspect * 0.65, uv.y * 0.65) + vec2(p.time * 0.018, p.time * 0.012);
    float wx = texture(u_WaveWarp0, warpUv).r - 0.5;
    float wy = texture(u_WaveWarp1, warpUv * 1.13 - vec2(p.time * 0.014, 0.0)).r - 0.5;
    // The picture only sways up and down, as on the footage. Speed and waves are approximate; the distance is the owner's
    // choice: more than this (it was 0.03) makes the windows behind the menu wobble.
    float sway = texture(u_WaveWarp1, vec2(uv.x * aspect * 0.7 + p.time * 0.04, uv.y * 0.35)).r - 0.42;
    vec2 refractedUv = clamp(uv + vec2(0.0, sway * 0.012), vec2(0.001), vec2(0.999));

    // Colour of the middle tone every twelfth of the height: footage 4d6x1CIgLSc, frames 200 to 560, clear of light and words.
    const vec3 DEPTH[13] = vec3[13](
        vec3(27, 235, 252), vec3(29, 207, 250), vec3(31, 165, 249), vec3(29, 136, 238), vec3(25, 115, 224), vec3(20, 96, 208),
        vec3(15, 82, 203), vec3(12, 69, 199), vec3(10, 59, 196), vec3(7, 48, 192), vec3(4, 36, 189), vec3(3, 27, 186), vec3(2, 20, 182));
    float line = clamp(uv.y, 0.0, 0.9999) * 12.0;
    vec3 water = mix(DEPTH[int(line)], DEPTH[int(line) + 1], fract(line)) / 255.0;
    vec3 below = mix(vec3(0.050, 0.290, 0.780), vec3(0.010, 0.095, 0.600), uv.y);
    // The night behind Config, every eighth of the height: the same footage, frame 7992, right of his shoulder.
    const vec3 NIGHT[9] = vec3[9](
        vec3(18, 48, 148), vec3(14, 37, 130), vec3(10, 20, 93), vec3(8, 14, 68), vec3(1, 5, 50), vec3(0, 3, 38), vec3(0, 3, 34),
        vec3(0, 3, 34), vec3(0, 3, 34));
    float deep = clamp(uv.y, 0.0, 0.9999) * 8.0;
    below = mix(below, mix(NIGHT[int(deep)], NIGHT[int(deep) + 1], fract(deep)) / 255.0, max(-p.surface, 0.0));
    water = mix(below, water, max(p.surface, 0.0));
    float tone = texture(u_Picture, refractedUv).r;
    vec3 col;
    if (p.picture < 1.0) {
        // Behind lists the picture only darkens, so text over it reads at least as well as over plain water.
        float shade = tone < 0.5 ? mix(0.68, 0.90, tone * 2.0) : mix(0.90, 1.0, tone * 2.0 - 1.0);
        col = water * mix(1.0, shade, p.picture);
    } else {
        // What the dark and the bright tone differ by, measured in the same places.
        vec3 dark = vec3(-3.0, -3.0, mix(-5.0, -18.0, smoothstep(0.15, 0.32, uv.y))) / 255.0;
        vec3 bright = vec3(32.0, 38.0, 4.0) / 255.0 * mix(1.0, 0.13, uv.y);
        col = water + (tone < 0.5 ? dark * (1.0 - tone * 2.0) : bright * (tone * 2.0 - 1.0)) * p.picture;
    }

    // Faint light bands near the surface: the game's texture, mixed by us (MM_UI_Camp_Wave is not rebuilt).
    vec2 cUv0 = vec2(uv.x * aspect * 0.9 + wx * 0.14 + p.time * 0.025, uv.y * 1.35 + wy * 0.14 - p.time * 0.018);
    vec2 cUv1 = vec2(uv.x * aspect * 0.55 - wy * 0.11 - p.time * 0.016, uv.y * 0.85 + wx * 0.11 + p.time * 0.012);
    float c0 = texture(u_Caustics, cUv0).r;
    float c1 = texture(u_Caustics, cUv1).r;
    float caustic = pow(clamp(c0 * 0.65 + c1 * 0.55, 0.0, 1.0), 1.6);
    float topMask = smoothstep(0.85, 0.0, uv.y) * (0.45 + 0.55 * smoothstep(0.15, 0.85, uv.x));
    col += vec3(0.24, 0.78, 1.0) * caustic * topMask * p.caustics_intensity;

    // Sunlight on the surface: flat shapes in two sizes, NamiTopAColor and NamiTopBColor with their alpha, added.
    const vec2 TILE = vec2(960.0, 300.0);
    vec2 at = vec2(uv.x * TILE.x, uv.y * 540.0);
    if (at.y < TILE.y - 0.5) {
        float tile = floor(p.light_shape / 2.0);
        vec2 cell = vec2(mod(tile, 3.0), floor(tile / 3.0));
        vec4 shapes = texture(u_WaterLight, (cell * TILE + clamp(at, vec2(0.5), TILE - 0.5)) / (TILE * vec2(3.0, 5.0)));
        vec2 on = mod(p.light_shape, 2.0) < 0.5 ? shapes.rg : shapes.ba;
        col += (vec3(0.827, 1.0, 1.0) * 0.294 * on.x + vec3(0.0, 0.831, 0.945) * 0.196 * on.y) * p.light * max(p.surface, 0.0);
    }

    out_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
