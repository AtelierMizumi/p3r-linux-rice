#version 440
// The game's opening wipe: a slanted edge runs in from the right with a strip of blue ahead of it; behind it is the desktop.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float edge; // where the edge meets the top of the frame
    vec2 size;  // of the picture, in units of the 1920x1080 frame
    float above;// the frame's own top in it
};
layout(binding = 1) uniform sampler2D src;

void main() {
    vec2 p = vec2(qt_TexCoord0.x * size.x, qt_TexCoord0.y * size.y - above);
    float e = edge - 653. * p.y / 1080. - p.x;
    vec4 strip = vec4(12., 34., 104., 255.) / 255. * .86 * smoothstep(-.8, .8, e);
    fragColor = mix(strip, texture(src, qt_TexCoord0), smoothstep(209.2, 210.8, e)) * qt_Opacity;
}
