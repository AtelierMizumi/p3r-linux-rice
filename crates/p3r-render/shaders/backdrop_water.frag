#version 450
// Composes animated P3R Camp water wave distortion, shimmering surface caustics, depth gradient, and
// hologram shards over the cobalt monochrome desktop snapshot.
layout(set = 0, binding = 0) uniform sampler2D u_MonoTex;
layout(set = 0, binding = 1) uniform sampler2D u_WaveWarp0;
layout(set = 0, binding = 2) uniform sampler2D u_WaveWarp1;
layout(set = 0, binding = 3) uniform sampler2D u_Caustics;
layout(set = 0, binding = 4) uniform sampler2D u_HologramMask;

layout(push_constant) uniform WaterParams {
    vec2 resolution;
    float time;
    float wave_opacity;
    float caustics_intensity;
    float hologram_alpha;
} p;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

void main() {
    float aspect = p.resolution.x / max(p.resolution.y, 1.0);
    vec2 uv = v_uv;

    // Gentle submerged wave refraction over the monochrome snapshot.
    vec2 warpUv = vec2(uv.x * aspect * 0.65, uv.y * 0.65) + vec2(p.time * 0.018, p.time * 0.012);
    float wx = texture(u_WaveWarp0, warpUv).r - 0.5;
    float wy = texture(u_WaveWarp1, warpUv * 1.13 - vec2(p.time * 0.014, 0.0)).r - 0.5;
    vec2 refractedUv = clamp(uv + vec2(wx, wy) * 0.008, vec2(0.001), vec2(0.999));

    vec3 base = texture(u_MonoTex, refractedUv).rgb;

    // Vertical cobalt depth gradient matching DT_CampParamCommon (deep navy bottom, radiant cyan-blue top).
    vec3 gradTop = vec3(0.05, 0.32, 0.92);
    vec3 gradBot = vec3(0.02, 0.07, 0.34);
    vec3 depthTint = mix(gradTop, gradBot, smoothstep(0.0, 1.0, uv.y));
    vec3 col = mix(base, depthTint, 0.42);
    col = max(col, vec3(0.02, 0.08, 0.32));

    // Upper water-surface caustic light bands (strongest in upper-right/top like 000543.png).
    vec2 cUv0 = vec2(uv.x * aspect * 0.9 + wx * 0.14 + p.time * 0.025, uv.y * 1.35 + wy * 0.14 - p.time * 0.018);
    vec2 cUv1 = vec2(uv.x * aspect * 0.55 - wy * 0.11 - p.time * 0.016, uv.y * 0.85 + wx * 0.11 + p.time * 0.012);
    float c0 = texture(u_Caustics, cUv0).r;
    float c1 = texture(u_Caustics, cUv1).r;
    float caustic = pow(clamp(c0 * 0.65 + c1 * 0.55, 0.0, 1.0), 1.6);
    float topMask = smoothstep(0.85, 0.0, uv.y) * (0.45 + 0.55 * smoothstep(0.15, 0.85, uv.x));
    col += vec3(0.24, 0.78, 1.0) * caustic * topMask * p.caustics_intensity;

    // Subtle floating hologram shard pattern in mid-field.
    vec2 hUvA = vec2(uv.x * aspect * 0.85 + p.time * 0.012, uv.y * 0.85 - p.time * 0.008);
    vec2 hUvB = vec2(uv.x * aspect * 1.15 - p.time * 0.009, uv.y * 1.15 + p.time * 0.010);
    float hA = texture(u_HologramMask, hUvA).a;
    float hB = texture(u_HologramMask, hUvB).a;
    float holo = clamp((hA * 0.6 + hB * 0.4) * p.hologram_alpha, 0.0, 0.5);
    col += vec3(0.12, 0.48, 0.95) * holo * p.wave_opacity * 3.0;

    out_color = vec4(clamp(col, 0.0, 1.0), 1.0);
}
