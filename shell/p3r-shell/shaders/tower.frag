#version 440
// The part of the tall picture of Tartarus that this 1920x1080 view shows. The stone is black until `lit` reaches 1, and
// fades to black at the edge where the tower goes on.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float lit;
    float rise;   // the picture's top on the view, in its units
    float tall;   // of the picture
    float from;   // where it begins, as a part of the view's width
    float above;  // how dark the upper edge is
    float below;
};
layout(binding = 1) uniform sampler2D src;

void main() {
    float y = qt_TexCoord0.y, v = (y * 1080. - rise) / tall, u = (qt_TexCoord0.x - from) / (1. - from);
    if (u < 0. || v < 0. || v > 1.) {
        fragColor = vec4(0.);
        return;
    }
    vec4 p = texture(src, vec2(u, v));
    float up = above * (y < .09 ? mix(.97, .8, y / .09) : .8 * (1. - clamp((y - .09) / .11, 0., 1.)));
    float down = below * (y < .92 ? .85 * clamp((y - .78) / .14, 0., 1.) : mix(.85, .97, (y - .92) / .08));
    float dark = 1. - (1. - (1. - lit) * .94) * (1. - up) * (1. - down);
    fragColor = vec4(mix(p.rgb, vec3(0., .012, .005) * p.a, dark), p.a) * qt_Opacity;
}
