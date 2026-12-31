// The classroom window and the water that fills it when the menu opens. The Dark Hour and its two rings are the desktop's own
// shader (shell/p3r-shell/shaders/night.frag); the water is drawn from numbers alone, so no picture of the game is needed for it.
const Water = (() => {
  const box = document.querySelector(".window"), canvas = document.getElementById("water");
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const gl = canvas.getContext("webgl2", { antialias: false, alpha: false });
  if (!gl) return null;

  const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D day, night;
uniform vec2 size;
uniform float focus, light, before, dark, ring, time, flood; // before: how light the picture outside the ring still is
uniform vec3 deep, body, hi;
out vec4 color;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
vec3 view(vec2 uv) {
  float wide = size.x / size.y, own = 16.0 / 9.0;
  vec2 s = wide > own ? vec2(1.0, own / wide) : vec2(wide / own, 1.0);
  vec2 p = uv * s + (1.0 - s) * vec2(focus, 0.5);
  vec2 d = (p - vec2(0.62, 0.42)) * vec2(own, 1.0);
  float r = length(d), w = 0.0;
  if (ring >= 0.0) w = exp(-pow((r - ring) / 0.035, 2.0)) + 0.6 * exp(-pow((r - ring + 0.28) / 0.035, 2.0));
  p = clamp(p - d / max(r, 1e-4) * vec2(1.0 / own, 1.0) * w * 0.03, 0.0, 1.0);
  float passed = ring < 0.0 ? 1.0 : 1.0 - smoothstep(ring - 0.1, ring, r);
  float edge = 0.55 * p.x + 0.45 * p.y;
  float k = smoothstep(edge - 0.12, edge + 0.12, mix(before, light, passed) * 1.24 - 0.12);
  vec3 t = mix(texture(night, p).rgb, texture(day, p).rgb, k);
  float l = dot(t, vec3(0.25, 0.60, 0.15));
  vec3 g = mix(vec3(0.0, 0.03, 0.022), vec3(0.52, 0.80, 0.36), pow(l, 1.7));
  float spread = mix(1.0 - dark, dark, passed);
  return mix(t, mix(g, t * vec3(0.30, 0.52, 0.36), 0.2), spread);
}
float crest(float x, float n) {
  return 0.030 * sin(x * (2.1 + n * 0.7) + time * (0.55 + n * 0.21) + n * 1.9) + 0.016 * sin(x * (4.7 - n) - time * 0.8 + n);
}
void main() {
  vec2 uv = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / size;
  float x = uv.x * size.x / size.y, top = 1.12 - flood * 1.75;
  float a = uv.y - top - crest(x, 0.0), b = uv.y - top - 0.055 - crest(x, 1.0), c = uv.y - top - 0.13 - crest(x, 2.0);
  float under = step(0.0, a);
  vec2 bend = under * 0.012 * vec2(noise(vec2(x * 5.0, uv.y * 7.0 - time * 0.4)) - 0.5, noise(vec2(x * 6.0 + time * 0.3, uv.y * 5.0)) - 0.5);
  vec3 t = view(uv + bend);
  // Hands of light from the surface, hard edged like the water of the menu.
  float depth = clamp(a / 1.1, 0.0, 1.0);
  float slant = x - uv.y * 0.32;
  float shaft = smoothstep(0.60, 0.64, noise(vec2(slant * 3.2 + time * 0.05, time * 0.12))) * (1.0 - smoothstep(0.1, 0.75, depth + 0.25 * noise(vec2(slant * 9.0, time * 0.2))));
  vec3 w = mix(body, deep, smoothstep(0.0, 1.0, depth));
  w = mix(w, mix(body, hi, 0.35), shaft * 0.35);
  vec3 sea = mix(t, w, clamp(0.55 + a * 1.3, 0.0, 0.93));
  // Bubbles: a ring with an open side, rising in columns.
  for (int i = 0; i < 2; i++) {
    float n = float(i), scale = 7.0 + 6.0 * n;
    vec2 q = vec2(x + 0.02 * sin(time + uv.y * 9.0), uv.y + time * (0.05 + 0.03 * n)) * scale, cell = floor(q);
    float h = hash(cell + 17.0 * n);
    vec2 o = fract(q) - 0.5 - 0.28 * (vec2(hash(cell + 3.1), hash(cell + 7.7)) - 0.5);
    float big = 0.05 + 0.13 * hash(cell + 9.4), far = length(o);
    sea = mix(sea, hi, step(0.86, h) * step(far, big) * step(big * 0.72, length(o + big * 0.16)) * 0.55 * (1.0 - depth * 0.6));
  }
  vec3 result = mix(t, mix(t, hi, 0.72), under);
  result = mix(result, mix(t, body, 0.62), step(0.0, b));
  result = mix(result, sea, step(0.0, c));
  color = vec4(result, 1.0);
}`;
  const compile = (type, source) => {
    const s = gl.createShader(type); gl.shaderSource(s, source); gl.compileShader(s);
    if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s));
    return s;
  };
  const program = gl.createProgram();
  gl.attachShader(program, compile(gl.VERTEX_SHADER, "#version 300 es\nvoid main(){gl_Position=vec4(vec2(gl_VertexID&1,gl_VertexID>>1)*4.0-1.0,0,1);}"));
  gl.attachShader(program, compile(gl.FRAGMENT_SHADER, FRAGMENT));
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program); gl.bindVertexArray(gl.createVertexArray());
  const at = name => gl.getUniformLocation(program, name), u = {};
  for (const n of ["day", "night", "size", "focus", "light", "before", "dark", "ring", "time", "flood", "deep", "body", "hi"]) u[n] = at(n);

  const texture = (unit, source) => {
    gl.activeTexture(gl.TEXTURE0 + unit); gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, source);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
  };
  const BLUE = { deep: [0.02, 0.06, 0.36], body: [0.03, 0.27, 0.95], hi: [0.42, 0.97, 0.99] };
  const GREEN = { deep: [0.0, 0.07, 0.035], body: [0.03, 0.36, 0.13], hi: [0.64, 1.0, 0.68] };

  let part = document.documentElement.dataset.part, light = part === "day" ? 1 : 0, before = light, tint = part === "dark" ? 1 : 0;
  let ring = -1, ready = false, seen = true, asked = false, last = 0, clock = 0, flood = 0;

  const flooded = () => Math.min(1, Math.max(0, scrollY / (innerHeight * 0.9)));
  function draw(now) {
    asked = false;
    if (!ready) return;
    const step = Math.min(0.2, (now - last) / 1000); last = now;
    const day = part === "day" ? 1 : 0, night = part === "dark" ? 1 : 0;
    if (calm.matches) { light = day; tint = night; ring = -1; flood = flooded(); }
    else {
      clock += step;
      if (ring < 0) light += Math.sign(day - light) * Math.min(Math.abs(day - light), step * 1.1);
      tint += Math.sign(night - tint) * Math.min(Math.abs(night - tint), step * 1.4);
      flood += (flooded() - flood) * (1 - Math.exp(-step * 9));
      if (ring >= 0) { ring += step * 1.1; if (ring > 1.7) ring = -1; }
    }
    if (!fits) { canvas.width = Math.round(box.clientWidth * scale); canvas.height = Math.round(box.clientHeight * scale); fits = true; }
    gl.viewport(0, 0, canvas.width, canvas.height);
    gl.uniform2f(u.size, canvas.width, canvas.height);
    gl.uniform1f(u.focus, innerWidth <= 832 ? 0.68 : 0.6);
    gl.uniform1f(u.light, light); gl.uniform1f(u.before, before); gl.uniform1f(u.dark, night); gl.uniform1f(u.ring, ring);
    gl.uniform1f(u.time, clock); gl.uniform1f(u.flood, flood);
    for (const n of ["deep", "body", "hi"]) gl.uniform3fv(u[n], BLUE[n].map((v, i) => v + (GREEN[n][i] - v) * tint));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    box.classList.add("wet");
    // A machine that cannot keep up gets a coarser picture instead of a jerky one.
    slow = step > 0.028 ? slow + 1 : Math.max(0, slow - 1);
    if (slow > 40 && scale > 0.5) { scale = Math.max(0.5, scale * 0.7); slow = 0; fits = false; }
    if (!calm.matches) ask();
  }
  function ask() { if (!asked && seen && !document.hidden) { asked = true; requestAnimationFrame(draw); } }
  const wake = () => { last = performance.now(); ask(); };

  let scale = Math.min(devicePixelRatio, 1.5), slow = 0;
  // A new size empties the canvas, so it is set right before the next picture and never after one.
  let fits = false;
  const fit = () => { fits = false; wake(); };
  new ResizeObserver(fit).observe(box);
  new IntersectionObserver(e => { seen = e[0].isIntersecting; if (seen) wake(); }).observe(box);
  document.addEventListener("visibilitychange", wake);
  addEventListener("scroll", () => { if (calm.matches) ask(); }, { passive: true });
  calm.addEventListener("change", wake);
  canvas.addEventListener("webglcontextlost", () => { ready = false; box.classList.remove("wet"); });

  const load = src => new Promise((done, fail) => { const i = new Image(); i.onload = () => done(i); i.onerror = fail; i.src = src; });
  Promise.all([load("media/day.webp"), load("media/night.webp")]).then(([a, b]) => {
    texture(0, a); texture(1, b); gl.uniform1i(u.day, 0); gl.uniform1i(u.night, 1); ready = true; wake();
  }, () => {});

  return { hour(next) { if (next === part) return; if (next === "dark" || part === "dark") { before = light; light = next === "day" ? 1 : 0; ring = 0; } part = next; wake(); } };
})();
