#version 450
// Test fixture written for this project: (x/width, y/height, 0, 1) from the fragment position.
layout(push_constant) uniform PC { vec2 size; } pc;
layout(location = 0) out vec4 outColor;
void main() {
    outColor = vec4(gl_FragCoord.xy / pc.size, 0.0, 1.0);
}
