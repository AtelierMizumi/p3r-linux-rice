#version 450
// The colour rule of the game's MB_UI_P_Hologram: hard light of a curve that runs across the screen and moves on where the
// glass is strong. Drawn twice, once to take light away and once to add it. The texture is `camp_light::shard_mask`.
layout(set = 0, binding = 0) uniform sampler2D tex;
layout(constant_id = 0) const bool ADDS_LIGHT = false;
layout(location = 0) in vec2 v_uv;
// r and g: the place on the curve, 0 to 8, as the high and the low byte of a 16-bit number. b and a: the pieces to draw.
layout(location = 1) in vec4 v_color;
layout(location = 0) out vec4 out_color;

const int CURVE = 64;

vec4 curve(float at) {
    float x = at * float(CURVE) - 0.5 + float(CURVE);
    int i = int(floor(x)), row = textureSize(tex, 0).y - 1;
    return mix(texelFetch(tex, ivec2(i % CURVE, row), 0), texelFetch(tex, ivec2((i + 1) % CURVE, row), 0), fract(x));
}

void main() {
    float rows = float(textureSize(tex, 0).y);
    bool on = all(greaterThanEqual(v_uv, vec2(0.0))) && all(lessThanEqual(v_uv, vec2(1.0)));
    // The last two rows are not the mask: an empty one and the curve.
    float m = on ? textureLod(tex, vec2(v_uv.x, v_uv.y * (rows - 2.0) / rows), 0.0).r : 0.0;
    ivec2 size = textureSize(tex, 0) - ivec2(0, 2);
    int piece = int(texelFetch(tex, clamp(ivec2(v_uv * vec2(size)), ivec2(0), size - 1), 0).g * 255.0 + 0.5);
    int wanted = int(v_color.b * 255.0 + 0.5) * 256 + int(v_color.a * 255.0 + 0.5);
    float weight = piece > 0 && (wanted >> (piece - 1) & 1) == 1 ? m * m : 0.0;
    vec4 c = curve((v_color.r * 65280.0 + v_color.g * 255.0) / 65535.0 * 8.0 + 0.1 * weight);
    vec3 d = (c.rgb - 0.5) * 2.0 * c.a * weight;
    out_color = vec4(ADDS_LIGHT ? max(d, 0.0) : abs(d), 1.0);
}
