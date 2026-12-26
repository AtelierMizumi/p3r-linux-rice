#version 440
// The black behind the midnight clocks, and the rings that open it onto the desktop. Premultiplied; light has no alpha.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float cover;
    float bend;
    float aspect;
    vec2 rings;
    vec2 centre;
};

void main() {
    float r = length((qt_TexCoord0 - centre) * vec2(aspect, 1.0));
    float open_ = rings.x < 0.0 ? 0.0 : 1.0 - smoothstep(rings.x - 0.004, rings.x + 0.004, r);
    float w = 0.0;
    if (rings.x >= 0.0) w += exp(-pow((r - rings.x) / 0.035, 2.0));
    if (rings.y >= 0.0) w += 0.6 * exp(-pow((r - rings.y) / 0.035, 2.0));
    fragColor = vec4(vec3(0.10, 0.42, 0.12) * w * bend * 16.0 * open_, cover * (1.0 - open_)) * qt_Opacity;
}
