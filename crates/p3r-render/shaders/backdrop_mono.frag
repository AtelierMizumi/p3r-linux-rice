#version 450
// Converts a captured desktop snapshot into the P3R cobalt monochrome water base using CA_UI_CampColorCurve
// and Laplacian ink edges (derived from MM_UI_P_Monochrome).
layout(set = 0, binding = 0) uniform sampler2D u_Snapshot;
layout(set = 0, binding = 1) uniform sampler2D u_ColorCurve;

layout(push_constant) uniform MonoParams {
    vec2 resolution;
    float input_scale;
    float contrast;
    float line_width;
    float alpha;
    float a_thresh;
    float b_thresh;
    float c_thresh;
    float d_thresh;
    float e_thresh;
    float param;
} p;

layout(location = 0) in vec2 v_uv;
layout(location = 0) out vec4 out_color;

void main() {
    vec3 srgb = texture(u_Snapshot, v_uv).rgb;
    vec3 raw = pow(max(srgb, vec3(0.0)), vec3(2.2));
    float scale = p.input_scale > 0.0 ? p.input_scale : 1.0;
    float rawLum = dot(vec3(0.2126, 0.7152, 0.0722), raw) * scale;
    float lum = clamp(((1.0 + p.contrast) - (-p.contrast)) * rawLum + (-p.contrast), 0.0, 1.0);

    float tA = lum < p.a_thresh ? 0.0 : 1.0;
    float tB = (lum < p.b_thresh ? 0.0 : 1.0) * p.b_thresh;
    float tC = (lum < p.c_thresh ? 0.0 : 1.0) * p.c_thresh;
    float tD = (lum < p.d_thresh ? 0.0 : 1.0) * p.d_thresh;
    float tE = (lum < p.e_thresh ? 0.0 : 1.0) * p.e_thresh;
    float band = clamp(max(max(tA, max(tB, tC)), max(tD, tE)) + 0.06, 0.02, 0.98);

    // Sample row 0 of CA_UI_CampColorCurve (the blue ramp lies at v ~ 0.0..0.015).
    vec3 curve = texture(u_ColorCurve, vec2(band, clamp(p.param, 0.0, 0.01))).rgb;

    vec2 stepUv = (1.0 / max(p.resolution, vec2(1.0))) * max(p.line_width, 0.0);
    vec3 c = max(raw, vec3(0.02));
    vec3 n0 = max(pow(max(texture(u_Snapshot, v_uv + vec2(stepUv.x, 0.0)).rgb, vec3(0.0)), vec3(2.2)), vec3(0.02));
    vec3 n1 = max(pow(max(texture(u_Snapshot, v_uv - vec2(stepUv.x, 0.0)).rgb, vec3(0.0)), vec3(2.2)), vec3(0.02));
    vec3 n2 = max(pow(max(texture(u_Snapshot, v_uv + vec2(0.0, stepUv.y)).rgb, vec3(0.0)), vec3(2.2)), vec3(0.02));
    vec3 n3 = max(pow(max(texture(u_Snapshot, v_uv - vec2(0.0, stepUv.y)).rgb, vec3(0.0)), vec3(2.2)), vec3(0.02));
    vec3 lap = ((min(n0, 0.9) + min(n1, 0.9) + min(n2, 0.9) + min(n3, 0.9)) - (min(c, 0.9) * 4.0)) * 1.5 - vec3(0.05);
    float edge = dot(vec3(0.299, 0.587, 0.114), clamp(lap, 0.0, 1.0));

    vec3 inked = clamp(curve - vec3(edge * 0.55), 0.0, 1.0);
    vec3 outRgb = mix(srgb, inked, p.alpha);
    out_color = vec4(max(outRgb, vec3(0.0)), 1.0);
}
