// Each vertex follows one bone. A row of `poses` is a moment, three texels are a bone's matrix.
VARYING float vDepth;
VARYING float vLimb;
VARYING vec4 vClip;

vec4 boneRow(int bone, int row) {
    int a = int(floor(frame));
    vec4 now = texelFetch(poses, ivec2(bone * 3 + row, a), 0);
    vec4 next = texelFetch(poses, ivec2(bone * 3 + row, min(a + 1, lastFrame)), 0);
    // Digits appear and vanish by their size: those switch at once, everything else glides.
    return abs(length(next.xyz) - length(now.xyz)) > 0.01 ? now : mix(now, next, fract(frame));
}

void MAIN() {
    int bone = int(UV0.x + 0.5);
    vec4 v = vec4(VERTEX, 1.0);
    vec3 p = vec3(dot(boneRow(bone, 0), v), dot(boneRow(bone, 1), v), dot(boneRow(bone, 2), v));
    vDepth = distance(p, CAMERA_POSITION);
    vLimb = UV0.y;
    vClip = VIEWPROJECTION_MATRIX * vec4(p, 1.0);
    POSITION = vClip;
}
