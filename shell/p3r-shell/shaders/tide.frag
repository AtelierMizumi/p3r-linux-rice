#version 440
// The water behind the date, after the game's MM_UI_Wave and MM_UI_WaveBack: four translucent waves are summed. The sum
// is the water's opacity, and it lights the letters under it, past their own colour where waves overlap. The part of
// the word no wave covers stays dark. Item space is 600 x 170 units, the top right corner of the game's 1920 x 1080.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float level;
    float wordWidth;
    float shore; // where the water begins
    vec4 drift;
    vec2 stir;
    vec3 place; // upper edge, height and width of the word
    vec4 base;
    vec4 font;
    vec4 back;
};
layout(binding = 1) uniform sampler2D forms;
layout(binding = 2) uniform sampler2D masks;
layout(binding = 3) uniform sampler2D edges;
layout(binding = 4) uniform sampler2D warp;
layout(binding = 5) uniform sampler2D word;

float letters(vec2 p) {
    vec2 q = (p - vec2(600.0 - wordWidth * place.z, place.x)) / place.zy;
    vec2 inside = step(vec2(0.0), q) * step(q, vec2(wordWidth, 140.0));
    return texture(word, q / vec2(wordWidth, 256.0)).a * inside.x * inside.y;
}

void main() {
    vec2 p = qt_TexCoord0 * vec2(600.0, 170.0);
    vec2 u = vec2((p.x - shore) / (600.0 - shore), (p.y + 2.0) / 256.0);
    vec2 a = u + vec2(drift.x, 0.20 * level), b = u + vec2(drift.y, 0.18 * level);
    vec2 c = u + vec2(drift.z, 0.16 * level), d = u + vec2(drift.w, 0.0);
    vec3 e = texture(edges, d).rgb;
    float sum = texture(forms, a).r + texture(forms, b).g + texture(forms, c).b + e.r;
    float bare = texture(masks, a).r * texture(masks, b).g * texture(masks, c).b * e.g;
    vec2 w = vec2(0.5 - texture(warp, vec2(u.x * 2.0 + stir.x, u.y * 2.0)).r,
                  0.5 - texture(warp, vec2(u.x * 2.0 - stir.y, u.y * 2.0)).g) * 0.015 * vec2(583.0, 256.0);
    float edge = u.x > 0.0 ? texture(edges, vec2(clamp(u.x, 0.002, 0.998), u.y)).b : 0.0;
    float water = clamp(edge * sum, 0.0, 1.0);
    vec3 colour = clamp(mix(base.rgb, font.rgb, sum * letters(p + w)), 0.0, 1.0);
    float dark = letters(p) * bare * 0.96 * (1.0 - water);
    fragColor = vec4(colour * water + back.rgb * dark, water + dark) * qt_Opacity;
}
