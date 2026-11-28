#version 450
// Flat 2D pass: canvas pixels to clip space, vertex colour and uv passed through. Ours, not the game's.
layout(location = 0) in vec2 pos;
layout(location = 1) in vec2 uv;
layout(location = 2) in vec4 color;
layout(push_constant) uniform Canvas { vec2 size; } canvas;
layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec4 v_color;
void main() {
    gl_Position = vec4(pos / canvas.size * 2.0 - 1.0, 0.0, 1.0);
    v_uv = uv;
    v_color = color;
}
