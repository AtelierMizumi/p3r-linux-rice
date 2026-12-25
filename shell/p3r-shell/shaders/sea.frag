#version 440
// The living wallpaper's water: caustic light over a deep-to-lit gradient. A period change spreads as a circle from the
// date: inside `reveal` the new colours, outside the old ones. Rendered small and enlarged; water has no fine edges.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    float time;
    float beat;
    float reveal;
    vec4 deep;
    vec4 lit;
    vec4 deepOld;
    vec4 litOld;
};

void main() {
    vec2 u = qt_TexCoord0;
    vec2 p = mod(vec2(u.x * 1.78, (1.0 - u.y) * 2.6) * 4.2, 6.2831853) - 250.0;
    vec2 i = p;
    float k = 1.0;
    for (int n = 0; n < 5; n++) {
        float s = (time + 20.0) * 0.35 * (1.0 - 3.5 / float(n + 1));
        i = p + vec2(cos(s - i.x) + sin(s + i.y), sin(s - i.y) + cos(s + i.x));
        k += 1.0 / length(vec2(p.x / (sin(i.x + s) / 0.005), p.y / (cos(i.y + s) / 0.005)));
    }
    k = 1.17 - pow(k / 5.0, 1.4);
    float light = pow(abs(k), 8.0);
    float d = distance(vec2(u.x * 1.78, u.y), vec2(0.975 * 1.78, 0.03));
    float now = step(d, reveal);
    vec3 a = mix(deepOld.rgb, deep.rgb, now);
    vec3 b = mix(litOld.rgb, lit.rgb, now);
    // Brighter towards the surface at the top, as in the Camp backdrop.
    float top = 1.0 - u.y;
    vec3 c = mix(a * (0.55 + 0.55 * top), b, clamp(light * (0.35 + 0.65 * top) * (1.0 + beat), 0.0, 1.0));
    float ring = smoothstep(0.05, 0.0, abs(d - reveal)) * step(reveal, 2.1);
    c = mix(c, b, ring * 0.8);
    fragColor = vec4(c, 1.0) * qt_Opacity;
}
