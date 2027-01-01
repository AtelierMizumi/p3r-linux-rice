#version 440
// A picture times a colour, laid over what is behind it or, with `add`, added to it as light.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float add;
    vec4 col;
};
layout(binding = 1) uniform sampler2D src;

void main() {
    vec4 p = texture(src, qt_TexCoord0);
    fragColor = vec4(p.rgb * col.rgb, p.a * (1. - add)) * qt_Opacity;
}
