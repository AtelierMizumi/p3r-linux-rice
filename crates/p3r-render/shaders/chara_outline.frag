#version 450

layout(push_constant) uniform OutlinePush {
    vec4 line_color_and_near; // rgb = line color (linear), w = near width (m)
    vec4 far_and_sign;        // x = far width (m), y = outline sign, z = share of the far width per metre
} p;

layout(location = 0) out vec4 out_color;

void main() {
    // MI_PC0051_OlOpCamp FillColor as extracted. How the game's Camp composition tints it
    // further is unknown (camp.compose_pass); no factor is invented here.
    out_color = vec4(max(p.line_color_and_near.rgb, vec3(0.0)), 1.0);
}
