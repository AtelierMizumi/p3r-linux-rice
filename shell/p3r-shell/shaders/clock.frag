// Grey before midnight, green after. Fades with depth, and the green also towards the edges, as measured in footage.
VARYING float vDepth;
VARYING float vLimb;
VARYING vec4 vClip;

vec3 toSrgb(vec3 c) {
    return mix(c * 12.92, 1.055 * pow(max(c, vec3(1e-5)), vec3(1.0 / 2.4)) - 0.055, step(vec3(0.0031308), c));
}

void MAIN() {
    float k = clamp(1.0 - vDepth / 10.0, 0.0, 1.0);
    vec2 q = vClip.xy / vClip.w;
    float edge = max(0.001, 1.0 - 0.9 * (q.x * q.x + 0.56 * q.y * q.y));
    vec3 lit = vec3(0.012, 0.30, 0.006) * pow(k, 0.8) * pow(edge, vLimb);
    vec3 c = toSrgb(mix(vec3(0.57 * k), lit, green) * light);
    // Where the light has died away the desktop shows, not a black shape.
    FRAGCOLOR = vec4(c, clamp(max(c.r, c.g) * 3.0, 0.0, 1.0));
}
