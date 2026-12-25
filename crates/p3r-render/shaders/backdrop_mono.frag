#version 450
// Turns the picture behind the menu into four flat tones and ink lines, like the classroom of the game under water.
// Output: r = how bright the water is there, 1.0 stands for a factor of 1.4. Drawn once per picture.
layout(set = 0, binding = 0) uniform sampler2D u_Picture;

layout(push_constant) uniform MonoParams {
    vec2 resolution;
    float low;   // luminance taken as black
    float high;  // luminance taken as white
    float mean;  // average tone, so a dark and a bright picture give water of the same brightness
} p;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

float luma(vec2 uv) {
    return dot(texture(u_Picture, uv).rgb, vec3(0.2126, 0.7152, 0.0722));
}

void main() {
    // Lengths are those of a screen 1080 lines high.
    vec2 px = vec2(p.resolution.y / 1080.0) / max(p.resolution, vec2(1.0));
    // A 5x5 grid, smoothed about the middle and about its four neighbours: leaves and grain must not turn into noise.
    float grid[25];
    for (int i = 0; i < 25; i++) {
        grid[i] = luma(v_uv + vec2(i % 5 - 2, i / 5 - 2) * 1.4 * px);
    }
    const float w[3] = float[3](1.0, 2.0, 1.0);
    float around[5] = float[5](0.0, 0.0, 0.0, 0.0, 0.0);
    const ivec2 at[5] = ivec2[5](ivec2(2, 2), ivec2(1, 2), ivec2(3, 2), ivec2(2, 1), ivec2(2, 3));
    for (int k = 0; k < 5; k++) {
        for (int j = 0; j < 9; j++) {
            ivec2 c = at[k] + ivec2(j % 3 - 1, j / 3 - 1);
            around[k] += grid[c.y * 5 + c.x] * w[j % 3] * w[j / 3] / 16.0;
        }
    }
    float range = max(p.high - p.low, 0.12);
    float l = clamp((around[0] - p.low) / range, 0.0, 1.0);
    float slope = (abs(around[2] - around[1]) + abs(around[4] - around[3])) / range;
    float soft = max(0.012, slope * 0.35);
    float tone = 0.0;
    const float cut[4] = float[4](0.20, 0.40, 0.62, 0.82);
    for (int i = 0; i < 4; i++) {
        tone += 0.25 * smoothstep(cut[i] - soft, cut[i] + soft, l);
    }
    float ink = smoothstep(0.09, 0.24, slope);
    float gain = clamp(0.92 + (tone - p.mean) * 0.55, 0.52, 1.25) * (1.0 - 0.38 * ink);
    out_color = vec4(gain / 1.4, 0.0, 0.0, 1.0);
}
