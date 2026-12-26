#version 440
// The camera's quick turn from the window to the classroom: both pictures side by side, blurred along the turn.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float turn; // 0 window, 1 classroom
    float blur; // share of the width
};
layout(binding = 1) uniform sampler2D from;
layout(binding = 2) uniform sampler2D to;

void main() {
    vec3 sum = vec3(0.);
    for (int i = 0; i < 20; i++) {
        float x = qt_TexCoord0.x + turn + (float(i) / 19. - .5) * blur;
        sum += x < 1. ? textureLod(from, vec2(max(x, 0.), qt_TexCoord0.y), 0.).rgb : textureLod(to, vec2(min(x - 1., 1.), qt_TexCoord0.y), 0.).rgb;
    }
    fragColor = vec4(sum / 20., 1.) * qt_Opacity;
}
