#version 440
// The desktop's picture in the Dark Hour: near black in the shadows, sick green in the light. Two rings may bend it.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float night;
    float bend;
    float aspect;
    vec2 rings;
    vec2 centre;
    vec4 glow; // the green of full light; alpha: how much of the picture's own colour stays
};
layout(binding = 1) uniform sampler2D source;

void main() {
    vec2 d = (qt_TexCoord0 - centre) * vec2(aspect, 1.0);
    float r = length(d);
    float w = 0.0;
    if (rings.x >= 0.0) w += exp(-pow((r - rings.x) / 0.035, 2.0));
    if (rings.y >= 0.0) w += 0.6 * exp(-pow((r - rings.y) / 0.035, 2.0));
    vec2 p = clamp(qt_TexCoord0 - d / max(r, 1e-4) * vec2(1.0 / aspect, 1.0) * w * bend, 0.0, 1.0);
    vec3 t = texture(source, p).rgb;
    float l = dot(t, vec3(0.25, 0.60, 0.15));
    vec3 g = mix(vec3(0.0, 0.03, 0.022), glow.rgb, pow(l, 1.7));
    vec3 dark = mix(g, t * vec3(0.30, 0.52, 0.36), glow.a);
    fragColor = vec4(mix(t, dark, night), 1.0) * qt_Opacity;
}
