#version 450
// Texture times vertex colour. Where u is 2 or more (FLAT_U in ui_pass.rs) only the texture's shape is used. Blending is chosen by the pipeline (see UiItem::blend), not here.
layout(set = 0, binding = 0) uniform sampler2D tex;
layout(location = 0) in vec2 v_uv;
layout(location = 1) in vec4 v_color;
layout(location = 0) out vec4 out_color;
void main() {
    if (v_uv.x >= 2.0) {
        out_color = vec4(v_color.rgb, texture(tex, v_uv - vec2(2.0, 0.0)).a * v_color.a);
    } else {
        out_color = texture(tex, v_uv) * v_color;
    }
}
