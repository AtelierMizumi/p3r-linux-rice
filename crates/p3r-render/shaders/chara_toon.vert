#version 450

layout(location = 0) in vec3 in_pos;
layout(location = 1) in vec3 in_normal;
layout(location = 2) in vec2 in_uv;
layout(location = 3) in uvec4 in_joints;
layout(location = 4) in vec4 in_weights;
layout(location = 5) in float in_line;

layout(set = 0, binding = 0) uniform FrameUbo {
    mat4 view_proj;
    mat4 view;
    mat4 chara_world;
    vec4 light_offset_view;
    vec4 camera_pos;       // xyz = normalized light direction in world space
    vec4 viewport_and_px; // xy = viewport size, zw = backdrop offset px
} u_frame;

layout(std430, set = 0, binding = 1) readonly buffer BonesSsbo {
    mat4 skin[];
} u_bones;

layout(location = 0) out vec2 v_uv;
layout(location = 1) out vec3 v_world_norm;
layout(location = 2) out vec3 v_world_pos;
layout(location = 3) out vec3 v_local_pos; // before skinning: stays with the part as it moves
layout(location = 4) out float v_line;

void main() {
    mat4 m_skin =
        u_bones.skin[in_joints.x] * in_weights.x +
        u_bones.skin[in_joints.y] * in_weights.y +
        u_bones.skin[in_joints.z] * in_weights.z +
        u_bones.skin[in_joints.w] * in_weights.w;

    mat4 model = u_frame.chara_world * m_skin;
    vec4 world_pos = model * vec4(in_pos, 1.0);

    vec3 local_n = dot(in_normal, in_normal) > 1e-8 ? in_normal : vec3(0.0, 1.0, 0.0);
    vec3 skinned_n = mat3(model) * local_n;
    vec3 world_norm = dot(skinned_n, skinned_n) > 1e-8 ? normalize(skinned_n) : vec3(0.0, 1.0, 0.0);

    v_uv = in_uv;
    v_line = in_line;
    v_local_pos = in_pos;
    v_world_norm = world_norm;
    v_world_pos = world_pos.xyz;
    gl_Position = u_frame.view_proj * world_pos;
}
