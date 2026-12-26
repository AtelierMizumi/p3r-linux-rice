#version 450

layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_normal;
layout(location = 2) in vec2 in_uv;
layout(location = 3) in uvec4 in_joints;
layout(location = 4) in vec4 in_weights;
layout(location = 5) in float in_line; // share of the width at this vertex, painted into the model

layout(set = 0, binding = 0) uniform FrameUbo {
    mat4 view_proj;
    mat4 view;
    mat4 chara_world;
    vec4 light_offset_view;
    vec4 camera_pos;
    vec4 viewport_and_px;
} u_frame;

layout(std430, set = 0, binding = 1) readonly buffer BonesSsbo {
    mat4 skin[];
} u_bones;

layout(push_constant) uniform OutlinePush {
    vec4 line_color_and_near; // rgb = line color (linear), w = near width (m)
    vec4 far_and_sign;        // x = far width (m), y = outline sign, z = share of the far width per metre
} p;

void main() {
    mat4 m_skin =
        u_bones.skin[in_joints.x] * in_weights.x +
        u_bones.skin[in_joints.y] * in_weights.y +
        u_bones.skin[in_joints.z] * in_weights.z +
        u_bones.skin[in_joints.w] * in_weights.w;

    mat4 model = u_frame.chara_world * m_skin;
    vec4 world_pos = model * vec4(in_pos, 1.0);

    vec3 local_n = dot(in_normal, in_normal) > 1e-8 ? in_normal : vec3(0.0);
    vec3 skinned_n = mat3(model) * local_n;
    float n_len2 = dot(skinned_n, skinned_n);
    vec3 world_norm = n_len2 > 1e-8 ? skinned_n * inversesqrt(n_len2) : vec3(0.0);

    vec4 view_pos = u_frame.view * world_pos;
    float dist_lerp = clamp(-view_pos.z * p.far_and_sign.z, 0.0, 1.0);
    float world_width = in_line * mix(p.line_color_and_near.w, p.far_and_sign.x, dist_lerp);

    world_pos.xyz += world_norm * (world_width * p.far_and_sign.y);
    gl_Position = u_frame.view_proj * world_pos;
}
