#version 440
// PRESS ANY BUTTON: an edge leaning like the game's empties the letters to their outline, stripes trailing it, then
// another fills them again.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 size;
    float lean;
    float upper;   // the lean is measured from here, in pixels
    float emptied; // everything left of it is outline, but for the stripes
    float filled;  // everything left of it is full again
};
layout(binding = 1) uniform sampler2D fill;
layout(binding = 2) uniform sampler2D line;

float band(float x, float a, float b) { return smoothstep(a - .7, a + .7, x) * (1. - smoothstep(b - .7, b + .7, x)); }

void main() {
    vec2 p = qt_TexCoord0 * size;
    float x = p.x + (p.y - upper) * lean;
    float d = emptied - x; // how far the edge has passed this point
    float full = 1. - smoothstep(-.7, .7, d);
    full = max(full, max(max(band(d, 14., 34.), band(d, 52., 76.)), max(band(d, 100., 130.), band(d, 170., 206.))));
    full = max(full, 1. - smoothstep(-.7, .7, x - filled));
    fragColor = mix(texture(line, qt_TexCoord0) * .88, texture(fill, qt_TexCoord0), full) * qt_Opacity;
}
