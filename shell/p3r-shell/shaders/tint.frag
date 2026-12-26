#version 440
// A white picture in any colour. With `bars` from 0 to 1 it appears in leaning stripes, 34 units apart, that widen.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float bars;
    vec2 place; // of the item, in the frame of 1920x1080
    vec2 size;
    vec4 col;
};
layout(binding = 1) uniform sampler2D src;

void main() {
    float a = texture(src, qt_TexCoord0).a * qt_Opacity;
    if (bars < 1.) {
        vec2 p = place + qt_TexCoord0 * size;
        float u = fract((p.x - 1300. - (1100. - p.y) * 4. / 3.) / 34.);
        a *= 1. - smoothstep(bars - .03, bars + .03, u);
    }
    fragColor = vec4(col.rgb, 1.) * col.a * a;
}
