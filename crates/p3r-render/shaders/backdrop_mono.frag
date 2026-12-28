#version 450
// The picture behind the menu in the three flat tones of the game: MM_UI_P_Monochrome with the values of its instance.
// Output: r = 0 the dark tone, 0.5 the middle one, 1 the bright one. backdrop_water.frag has the colours. Drawn once per
// picture.
layout(set = 0, binding = 0) uniform sampler2D u_Picture;

layout(push_constant) uniform MonoParams {
    vec2 resolution;
    float low;   // red taken as black
    float high;  // red taken as white
} p;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

// The game asks the red channel alone.
float red(vec2 uv) {
    return texture(u_Picture, uv).r;
}

float linear(float v) {
    return pow(max(v, 0.0), 2.2);
}

void main() {
    // Lengths are those of a screen 1080 lines high.
    vec2 px = vec2(p.resolution.y / 1080.0) / max(p.resolution, vec2(1.0));
    // A 5x5 grid, smoothed about the middle and about its four neighbours: small text and grain must not turn into noise.
    float grid[25];
    for (int i = 0; i < 25; i++) {
        grid[i] = red(v_uv + vec2(i % 5 - 2, i / 5 - 2) * px);
    }
    const float w[3] = float[3](1.0, 2.0, 1.0);
    float around[5] = float[5](0.0, 0.0, 0.0, 0.0, 0.0);
    const ivec2 at[5] = ivec2[5](ivec2(2, 2), ivec2(1, 2), ivec2(3, 2), ivec2(2, 1), ivec2(2, 3));
    float range = max(p.high - p.low, 0.12);
    for (int k = 0; k < 5; k++) {
        for (int j = 0; j < 9; j++) {
            ivec2 c = at[k] + ivec2(j % 3 - 1, j / 3 - 1);
            around[k] += grid[c.y * 5 + c.x] * w[j % 3] * w[j / 3] / 16.0;
        }
        around[k] = clamp((around[k] - p.low) / range, 0.0, 1.0);
    }
    float slope = abs(around[2] - around[1]) + abs(around[4] - around[3]);
    float soft = max(0.008, slope * 0.3);
    // B_Threshold 0.14 and E_Threshold 0.36, as stored values.
    const float DARK = 0.409, BRIGHT = 0.636;
    float tone = 0.5 * smoothstep(DARK - soft, DARK + soft, around[0]) + 0.5 * smoothstep(BRIGHT - soft, BRIGHT + soft, around[0]);
    // MF_UI_ColorDifferenceOutline: a point darker than its neighbours becomes a line.
    float edge = -4.0 * clamp(linear(around[0]), 0.02, 0.9);
    for (int k = 1; k < 5; k++) {
        edge += clamp(linear(around[k]), 0.02, 0.9);
    }
    float ink = smoothstep(0.0, 0.3, edge * 1.5 - 0.05) * smoothstep(0.12, 0.3, range);
    out_color = vec4(tone * (1.0 - ink), 0.0, 0.0, 1.0);
}
