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
    float picture; // how strongly the picture shows, 0 to 1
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
    vec2 refractedUv = clamp(uv + vec2(wx, wy) * 0.008, vec2(0.001), vec2(0.999));

    // Depth of the water, measured on the Root footage every 40 lines: cyan at the surface, pure blue below.
    vec3 sky = mix(vec3(0.227, 0.980, 0.992), vec3(0.235, 0.690, 0.990), smoothstep(0.0, 0.20, uv.y));
    sky = mix(sky, vec3(0.160, 0.490, 0.870), smoothstep(0.16, 0.42, uv.y));
    vec3 deep = mix(vec3(0.070, 0.350, 0.800), vec3(0.045, 0.265, 0.760), smoothstep(0.42, 0.62, uv.y));
    deep = mix(deep, vec3(0.010, 0.095, 0.720), smoothstep(0.60, 0.95, uv.y));
    vec3 water = mix(sky, deep, smoothstep(0.38, 0.52, uv.y));
    vec3 below = mix(vec3(0.050, 0.290, 0.780), vec3(0.010, 0.095, 0.600), uv.y);
    below = mix(below, below * vec3(0.20, 0.22, 0.50), max(-p.surface, 0.0));
    water = mix(below, water, max(p.surface, 0.0));
    // Below full strength the picture only darkens, so text over it reads at least as well as over plain water.
    float gain = texture(u_Picture, refractedUv).r * 1.4;
    gain = mix(1.0, p.picture < 1.0 ? min(gain / 1.14, 1.0) : gain, p.picture);
    vec3 col = water * gain;

    // Upper water-surface caustic light bands (strongest in upper-right/top like 000543.png).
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
