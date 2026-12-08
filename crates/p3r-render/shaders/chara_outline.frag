#version 450

layout(push_constant) uniform OutlinePush {
    vec4 line_color_and_near; // rgb = line color (linear), w = near width (m)
    vec4 far_and_sign;        // x = far width (m), y = outline sign (+1.0), zw = reserved
} p;

layout(location = 0) out vec4 out_color;

void main() {
    vec3 col = mix(p.line_color_and_near.rgb * 0.08, vec3(0.004, 0.010, 0.036), 0.5);
    out_color = vec4(max(col, vec3(0.0)), 1.0);
}
