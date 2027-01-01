#version 440
// A sender's picture the way the game's mail shows people and shops: cut to a leaning shape and printed in three tones of
// one colour, by how light the picture is.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec4 deep;
    vec4 middle;
    vec4 light;
    vec4 paper; // behind a picture with holes
};
layout(binding = 1) uniform sampler2D picture;
layout(binding = 2) uniform sampler2D shape;

void main() {
    vec4 p = texture(picture, qt_TexCoord0);
    float l = dot(p.a > 0.0 ? p.rgb / p.a : vec3(0.0), vec3(0.299, 0.587, 0.114));
    vec3 tone = l < 0.5 ? mix(deep.rgb, middle.rgb, l * 2.0) : mix(middle.rgb, light.rgb, l * 2.0 - 1.0);
    float a = texture(shape, qt_TexCoord0).a * qt_Opacity;
    fragColor = vec4(mix(paper.rgb, tone, p.a), 1.0) * a;
}
