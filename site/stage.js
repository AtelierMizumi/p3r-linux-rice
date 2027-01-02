// One picture for the whole journey: the desktop at the visitor's hour, the recorded menu and its pages over it, the water that
// rises with the scroll until the page is in the menu's sea and then runs off Tartarus, and the moon there, which opens on the
// lock screen. Everything is a recording of the running desktop; this file only
// decides which of it shows where. The Dark Hour's rings are shell/p3r-shell/shaders/night.frag and Midnight.js, the closing
// circles are crates/p3r-daemon/src/wipe.rs.
const Stage = (() => {
  const box = document.querySelector(".screen"), canvas = document.getElementById("stage"), root = document.documentElement;
  const calm = matchMedia("(prefers-reduced-motion: reduce)");
  const ROWS = 9;

  // Both recordings. `bar` is the bar's height, `date` the width the live date covers, `card` the line in the menu's card.
  // `safe` is where the game's own 16:9 picture lies: left edge, upper edge, size of one of its 1920 units.
  const SHAPES = {
    wide: { w: 2376, h: 1080, bar: 56, date: 346.5, card: [410, 60, 292, 36], safe: [228, 0, 1] },
    tall: { w: 1280, h: 1600, bar: 89.6, date: 554.4, card: [121, 480, 190, 24], safe: [0, 440, 2 / 3] }
  };
  // Seconds in the two films. Opening: foam, rest, one step down and back. Rows: one block for every row, the step and then the
  // recorded sway forth and back (`sway`, a loop whose seam lies where it stands still).
  const OPEN = { rest: 1.35, step: 1.95, back: 2.85, end: 3.55 };
  const BLOCK = 4.4;
  const downAt = row => row * BLOCK, restAt = row => downAt(row) + 0.6;
  const sway = row => [downAt(row) + 104 / 60, downAt(row) + 255 / 60];

  // A page is its opening out of the list, two steps down and the way back. Every stop ends in a loop like the rows'.
  const SWAY = 0.3, frame = x => Math.round(x * 60) / 60;
  function blocks(lengths) {
    let at = 0;
    const stops = lengths.map(m => {
      const from = at, calm = from + frame(m + SWAY * Math.PI / 2);
      at += frame(m + SWAY * (Math.PI / 2 + 2 * Math.PI) + 0.1);
      return { from, rest: from + Math.max(0.6, m - 0.5), loop: [calm, calm + frame(2 * Math.PI * SWAY)] };
    });
    return { stops, out: at };
  }
  const PAGE = blocks([1.9, 1.1, 1.1]), SYSTEM = blocks([5.4, 1.1, 1.5, 1.3, 1.3, 1.5]), DEEP = blocks([1.9, 1.1, 1.5, 1.3, 1.3, 1.5]), TOWER = blocks([0.3, 1.5, 1.5, 1.5]);
  const NAMES = ["skill", "item", "equip", "persona", "stats", "quest", "link", "calendar", "system"];
  // Six pages have a second layer, and System opens Shortcuts. Their film is a list (stops 0 and 1, and 5 after a card) and three
  // cards of things on it, or the three tabs of Shortcuts (2 to 4): Enter opens one, Esc goes back to the list.
  const LAYERED = ["item", "equip", "persona", "stats", "quest", "link"];
  const CARDS = [2, 4], BACK = 5;
  // Both moves were recorded on one card. From any other place they begin where no portrait and no number is on the glass.
  const TURNED = 0.2, CLOSED = 0.42;
  const AWAY = 1.2; // the way back from a page
  // When the card of the list is gone on the way into a page, and back on the way out of it.
  const CARD = {
    wide: [[0.2, 0.167], [0.18, 0.167], [0.133, 0.167], [0.133, 0.167], [0.15, 0.15], [0.2, 0.167], [0.15, 0.167], [0.25, 0.167], [0.1, 0.167]],
    tall: [[0.133, 0.083], [0.15, 0.083], [0.1, 0.083], [0.1, 0.083], [0.117, 0.1], [0.167, 0.083], [0.117, 0.083], [0.217, 0.083], [0.07, 0.083]]
  };
  const LOCK_K = 2 / 3; // size of the title on the upright lock screen
  const PULSE = 4.2; // one breath of "Press any button"
  const FLIP = 3.7, OPENS = 6.88; // of the midnight film: the clocks turn green, the dial opens

  let shape = Hours.shape(), part = root.dataset.part, state = "desk", row = 0, held = false, flood = 0, touring = false;
  let stop = 0, drain = 0, hole = 0, floor = 0, rode = false, riding = false, opening = false, veil = 1, over = false;
  const told = []; // listeners
  const tell = () => { root.dataset.shown = state; for (const f of told) f(); };

  const gl = canvas.getContext("webgl2", { antialias: false, alpha: false });
  const FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D deskA, deskB, filmA, filmB, dateA, dateB, cardT, towerA, towerB, lockA, lockB;
uniform vec2 size;
uniform vec4 deskCam, filmCam;  // what part of the recording fills the window: corner, extent
uniform vec3 bar;               // height of the bar, left edge of the date, film time below which the bar hangs on the edges
uniform vec4 cardBox, safe, towerCam, lockCam;
uniform vec3 moon;              // the hole in the moon through which the lock screen comes: middle, radius
uniform float drain, fadeT, fadeL, veil, dial, filmAspect; // dial: how far the midnight clock has opened, below 0 when it is not shown
uniform float turn, ringed, time, flood, over, cardOn, fade, filmOn, aspect, tall, foam;
uniform vec2 rings, close;      // close: how far the circles have grown, 0 when none
uniform vec3 deep, body, hi;
out vec4 color;

float hash(vec2 p) { return fract(sin(dot(p, vec2(127.1, 311.7))) * 43758.5453); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
// The bar belongs to the edges of the window, however much of the recording is cut off.
vec2 hang(vec2 uv, vec4 cam) {
  vec2 p = cam.xy + uv * cam.zw;
  if (uv.y * cam.w < bar.x) p = vec2(uv.x * cam.z < 0.105 ? uv.x * cam.z : 1.0 - (1.0 - uv.x) * cam.z, uv.y * cam.w);
  return p;
}
vec3 dated(vec3 t, vec2 p, float k) {
  vec2 q = vec2((p.x - bar.y) / (1.0 - bar.y), p.y / bar.x);
  return q.x > 0.0 && q.y < 1.0 ? mix(texture(dateA, clamp(q, 0.0, 1.0)).rgb, texture(dateB, clamp(q, 0.0, 1.0)).rgb, k) : t;
}
vec3 desk(vec2 uv) {
  vec2 c = vec2(0.481, 0.495), d = (uv - c) * vec2(aspect, 1.0);
  float r = length(d), w = 0.0, k;
  if (ringed > 0.5) {
    if (rings.x >= 0.0) w += exp(-pow((r - rings.x) / 0.035, 2.0));
    if (rings.y >= 0.0) w += 0.6 * exp(-pow((r - rings.y) / 0.035, 2.0));
    k = 1.0 - smoothstep(rings.x - 0.1, rings.x, r);
  } else {
    float edge = 0.55 * uv.x + 0.45 * uv.y;
    k = smoothstep(edge - 0.12, edge + 0.12, turn * 1.24 - 0.12);
  }
  vec2 p = hang(clamp(uv - d / max(r, 1e-4) * vec2(1.0 / aspect, 1.0) * w * 0.03, 0.0, 1.0), deskCam);
  return dated(mix(texture(deskA, p).rgb, texture(deskB, p).rgb, k), p, k);
}
vec3 two(sampler2D a, sampler2D b, vec4 cam, vec2 uv, float k) {
  vec2 p = cam.xy + clamp(uv, 0.0, 1.0) * cam.zw;
  return k > 0.0 ? mix(texture(a, p).rgb, texture(b, p).rgb, k) : texture(a, p).rgb;
}
vec3 film(vec2 uv) {
  vec2 p = foam > 0.5 ? hang(uv, filmCam) : filmCam.xy + uv * filmCam.zw;
  if (dial > -0.5) { // the desktop inside the opening clock has the live date
    bool inside = length((p - vec2(0.481, 0.495)) * vec2(filmAspect, 1.0)) < dial;
    vec2 h = hang(uv, filmCam);
    bool floorSign = inside && h.y < bar.x && h.x < 1.8 * bar.x / filmAspect; // only the signs hang on the edges, the clock's hand goes on behind them
    vec3 t = texture(filmA, floorSign ? h : p).rgb;
    return inside ? dated(t, h, 1.0) : t;
  }
  // Narrow windows cut the recorded key hints in half: there the water under them is shown instead.
  float cutOff = tall * (1.0 - foam) * smoothstep(0.58, 0.64, p.x) * smoothstep(0.645, 0.662, p.y) * (1.0 - smoothstep(0.716, 0.733, p.y));
  vec3 t = texture(filmA, p).rgb;
  if (cutOff > 0.0) t = mix(t, texture(filmA, p + vec2(0.0, 0.078)).rgb, cutOff);
  if (fade > 0.0) t = mix(t, mix(texture(filmB, p).rgb, texture(filmB, p + vec2(0.0, 0.078)).rgb, cutOff), fade);
  if (foam > 0.5) t = dated(t, p, 1.0);
  vec2 q = (p - cardBox.xy) / cardBox.zw;
  // The card is black on white; what is coloured there is foam in front of it, and stays.
  if (q.x > 0.0 && q.x < 1.0 && q.y > 0.0 && q.y < 1.0) {
    float grey = 1.0 - smoothstep(0.06, 0.2, max(t.r, max(t.g, t.b)) - min(t.r, min(t.g, t.b)));
    t = mix(t, texture(cardT, q).rgb, max(cardOn, grey));
  }
  return t;
}
float crest(float x, float n) {
  return 0.030 * sin(x * (2.1 + n * 0.7) + time * (0.55 + n * 0.21) + n * 1.9) + 0.016 * sin(x * (4.7 - n) - time * 0.8 + n);
}
vec3 above(vec2 uv) {
  if (over < 0.5) return desk(uv);
  if (close.x > 0.0) {
    vec2 at = uv * vec2(aspect, 1.0);
    if (length(at - vec2(437.0 / 1920.0 * aspect, 1004.0 / 1080.0)) < close.x || length(at - vec2(1396.0 / 1920.0 * aspect, 92.0 / 1080.0)) < close.y) return desk(uv);
  }
  return veil < 1.0 ? mix(desk(uv), film(uv), veil) : film(uv);
}
void main() {
  vec2 uv = vec2(gl_FragCoord.x, size.y - gl_FragCoord.y) / size;
  if (moon.z > 0.0) {
    vec2 d = (uv - moon.xy) * vec2(aspect, 1.0);
    float r = length(d), w = exp(-pow((r - moon.z) / 0.035, 2.0));
    vec2 p = uv - d / max(r, 1e-4) * vec2(1.0 / aspect, 1.0) * w * 0.03;
    float k = 1.0 - smoothstep(moon.z - 0.012, moon.z, r);
    color = vec4(mix(k < 1.0 ? two(towerA, towerB, towerCam, p, fadeT) : vec3(0), k > 0.0 ? two(lockA, lockB, lockCam, p, fadeL) : vec3(0), k), 1.0);
    return;
  }
  if (drain >= 1.0) { color = vec4(two(towerA, towerB, towerCam, uv, fadeT), 1.0); return; }
  // The same water rises over the desktop and runs off the tower.
  float level = drain > 0.0 ? 1.0 - drain : flood;
  if (level <= 0.0) { color = vec4(above(uv), 1.0); return; }
  float x = uv.x * aspect, top = 1.06 - level * 1.34;
  float a = uv.y - top - crest(x, 0.0), b = uv.y - top - 0.055 - crest(x, 1.0), c = uv.y - top - 0.13 - crest(x, 2.0);
  vec3 result;
  if (a < 0.0) result = drain > 0.0 ? two(towerA, towerB, towerCam, uv, fadeT) : above(uv);
  else {
    // Just under the surface the picture bends; deeper it is still.
    float near = exp(-max(c, 0.0) * 5.0);
    vec2 bend = near * 0.03 * vec2(noise(vec2(x * 5.0, uv.y * 7.0 - time * 0.4)) - 0.5, noise(vec2(x * 6.0 + time * 0.3, uv.y * 5.0)) - 0.5);
    vec2 p = clamp(uv + bend, 0.0, 1.0);
    if (c > 0.0) {
      vec3 sea = mix(body, deep, clamp(c / 0.9, 0.0, 1.0));
      result = mix(mix(sea, film(p), filmOn), mix(body, hi, 0.25), near * 0.35);
      for (int i = 0; i < 2; i++) {
        float n = float(i), scale = 7.0 + 6.0 * n;
        vec2 q = vec2(x + 0.02 * sin(time + uv.y * 9.0), uv.y + time * (0.05 + 0.03 * n)) * scale, cell = floor(q);
        float h = hash(cell + 17.0 * n);
        vec2 o = fract(q) - 0.5 - 0.28 * (vec2(hash(cell + 3.1), hash(cell + 7.7)) - 0.5);
        float big = 0.05 + 0.13 * hash(cell + 9.4), far = length(o);
        result = mix(result, hi, step(0.80, h) * step(far, big) * step(big * 0.72, length(o + big * 0.16)) * 0.7 * near);
      }
    } else result = mix(drain > 0.0 ? two(towerA, towerB, towerCam, p, fadeT) : above(p), b > 0.0 ? body : hi, b > 0.0 ? 0.62 : 0.72);
  }
  color = vec4(result, 1.0);
}`;

  let program = null;
  const u = {};
  function build() {
    const compile = (type, source) => {
      const s = gl.createShader(type); gl.shaderSource(s, source); gl.compileShader(s);
      if (!gl.getShaderParameter(s, gl.COMPILE_STATUS)) console.error(gl.getShaderInfoLog(s));
      return s;
    };
    const p = gl.createProgram();
    gl.attachShader(p, compile(gl.VERTEX_SHADER, "#version 300 es\nvoid main(){gl_Position=vec4(vec2(gl_VertexID&1,gl_VertexID>>1)*4.0-1.0,0,1);}"));
    gl.attachShader(p, compile(gl.FRAGMENT_SHADER, FRAGMENT));
    gl.linkProgram(p);
    if (!gl.getProgramParameter(p, gl.LINK_STATUS)) return;
    gl.useProgram(p); gl.bindVertexArray(gl.createVertexArray());
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i).name; u[n] = gl.getUniformLocation(p, n); }
    program = p;
  }
  if (gl) build();

  const texture = () => {
    const t = gl.createTexture(); gl.bindTexture(gl.TEXTURE_2D, t);
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, 1, 1, 0, gl.RGB, gl.UNSIGNED_BYTE, new Uint8Array(3));
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    return t;
  };
  const fill = (t, source) => { gl.activeTexture(gl.TEXTURE7); gl.bindTexture(gl.TEXTURE_2D, t); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, source); };
  const NAMES_T = ["deskA", "deskB", "filmA", "filmB", "dateA", "dateB", "cardT", "towerA", "towerB", "lockA", "lockB"];
  const T = program && Object.fromEntries(NAMES_T.map(n => [n, texture()]));

  // Stills
  const stills = {};
  const still = (s, p, kind = "") => stills[kind + s + p] ||= new Promise((done, fail) => { const i = new Image(); i.onload = () => i.decode().then(() => done(i), () => done(i)); i.onerror = fail; i.src = `media/${kind}${s}${p && "-" + p}.webp`; });

  // Films. One element each.
  const films = {};
  const light2 = () => part === "day" ? "day" : "night"; // the menu and the lock screen look the same at midnight as at night
  const tail = () => shape === "wide" ? "hd" : "tall"; // the tower and the lock screen were recorded at 16:9 for wide windows
  const file = kind => ({ open: `open-${shape}-${part}`, rows: `rows-${shape}-${light2()}`, tower: `tower-${tail()}`, lock: `lock-${light2()}-${tail()}` })[kind] || `${kind}-${shape}`;
  function drop(kind) { const f = films[kind]; if (f) { f.video.pause(); f.video.removeAttribute("src"); f.video.load(); delete films[kind]; } }
  function load(kind) {
    const name = file(kind);
    if (films[kind]?.name === name) return films[kind];
    films[kind]?.video.removeAttribute("src");
    // One page is kept at a time, so a long visit does not fill the memory.
    if (NAMES.includes(kind)) for (const n of NAMES) if (films[n] && films[n] !== menu.live) drop(n);
    const video = document.createElement("video");
    video.muted = video.playsInline = true; video.preload = "auto"; video.src = `media/${name}.mp4`;
    const film = films[kind] = { name, kind, video, playing: false };
    video.addEventListener("canplay", () => { film.ready = true; for (const f of told) f(); wake(); });
    video.load();
    return film;
  }
  const play = film => { film.playing = true; film.video.play().catch(() => {}); };
  const halt = film => { film.playing = false; film.video.pause(); };

  // A deck shows one film; the picture last shown stays behind while the next moment is sought.
  const deck = (a, b) => ({ a, b, live: null, loop: null, fade: 0, fading: false, waiting: false, on: false });
  const menu = deck("filmA", "filmB"), tower = deck("towerA", "towerB"), lock = deck("lockA", "lockB"), decks = [menu, tower, lock];
  // Goes to a moment of a film. The old picture stays until the new one is there, then gives way in an eighth of a second.
  function cut(d, film, at, range, hard) {
    if (d.live && d.live !== film) halt(d.live);
    if (d.on && !hard) { [T[d.a], T[d.b]] = [T[d.b], T[d.a]]; d.fade = 1; d.fading = false; } else d.fade = 0;
    d.waiting = true; d.live = film; d.loop = range;
    const v = film.video, stamp = film.stamp = (film.stamp || 0) + 1;
    const go = () => {
      if (d.live !== film || film.stamp !== stamp) return;
      d.waiting = false; d.fading = true; d.on = true;
      if (!calm.matches) play(film);
      wake();
    };
    if (Math.abs(v.currentTime - at) < 0.01 && v.readyState >= 2 && !v.seeking) go();
    else { v.addEventListener("seeked", go, { once: true }); v.currentTime = at; }
  }
  const time = d => d.live ? d.live.video.currentTime : 0;
  const goOn = d => { if (d.loop && time(d) >= d.loop[1]) cut(d, d.live, d.loop[0] + Math.min(0.1, time(d) - d.loop[1]), d.loop, true); };
  const stopAt = (d, film, s, step, skip = 0) => cut(d, film, calm.matches ? s.loop[0] : step ? s.from + skip : s.rest, s.loop);

  // Camera: as much of the recording as fits the window, upright windows looking at the window in front first, then the list.
  const fit = (w0, h0) => { const W = box.clientWidth, H = box.clientHeight, k = Math.max(W / w0, H / h0); return [W / k / w0, H / k / h0]; };
  const within = (x, w) => Math.min(1 - w, Math.max(0, x));
  // Where an upright window looks on each page: first at its name, then at what moves there.
  const LOOK = [[0, 0.325], [0, 0.325], [0, 0.2], [0, 0.325], [0, 0.14], [0, 0], [0, 0], [0, 0], [0, 0.325]], FACE = [0, 0, 0, 0.3, 0.36, 0, 0, 0, 0];
  function camera(at) {
    const S = SHAPES[shape], [w, h] = fit(S.w, S.h);
    const x = shape === "wide" ? 0.5 - w / 2 : at === "menu" ? 0.06 : at === "dial" ? 0.481 - w / 2 : typeof at === "number" ? at : 0.97 - w;
    return [within(x, w), (1 - h) * (shape === "wide" && at !== "dial" ? 1 : shape === "wide" ? 0.5 : 0.35), w, h];
  }
  const towerCam = () => { const [w, h] = shape === "wide" ? fit(1920, 1080) : fit(1280, 1600); return [0, (1 - h) * (shape === "wide" ? 0.6 : 0.4), w, h]; };
  // Upright windows show the title and, when there is room, all of the hero: never half a face.
  const lockCam = () => { let [w, h] = shape === "wide" ? fit(1920, 1080) : fit(1280, 1600); if (shape === "tall" && w > 0.655 && w < 0.95) { h *= 0.655 / w; w = 0.655; } const x = shape === "tall" && opening ? (1 - w) * turned() : 0; return [x, (1 - h) * (shape === "wide" ? 0.5 : 0.4), w, h]; };
  // Once a key is pressed the password stands on the right: an upright window turns there while the recording is a blur.
  const turned = () => lock.waiting ? 0 : opening === "done" ? 1 : ease(clamp((time(lock) - PULSE - 0.05) / 0.3));
  // The middle of the moon over the tower, in the window.
  const moonAt = c => { const [x, y] = shape === "wide" ? [0.28, 0.04] : [0.12, 0.13]; return [(x - c[0]) / c[2], (y - c[1]) / c[3]]; };

  let light = { from: part, turn: 1, ring: -1 }, clock = 0, last = 0, asked = false, seen = true, ready = false, fits = false, slow = 0;
  let scale = Math.min(devicePixelRatio || 1, 1.5), closing = -1, pan = 0, look = 0, face = 0, wet = "", leaving = false, flipped = true, late = false, before = part, passed = false;
  const RING_A = [[0, .0999], [.0333, .0999], [.3472, .8662], [.5667, .9359], [.9667, .9865]], RING_B = [[0, .0999], [.0333, .0999], [.3802, .8114], [.5667, .8912], [1, 1]];
  const along = (keys, t) => {
    for (let i = 1; i < keys.length; i++) if (t <= keys[i][0]) {
      const f = Math.min(1, Math.max(0, (t - keys[i - 1][0]) / (keys[i][0] - keys[i - 1][0])));
      return keys[i - 1][1] + (keys[i][1] - keys[i - 1][1]) * f * f * (3 - 2 * f);
    }
    return keys[keys.length - 1][1];
  };
  const clamp = x => Math.min(1, Math.max(0, x)), ease = x => x * x * (3 - 2 * x);
  const flooded = () => clamp(scrollY / (innerHeight * 0.9));
  // How far a later scene has come up from the lower edge of the window.
  const scenes = ["tower", "lock", "install"].map(id => document.getElementById(id));
  const come = i => clamp((innerHeight - scenes[i].getBoundingClientRect().top) / (innerHeight * 0.9));
  const BLUE = { deep: [0.02, 0.06, 0.36], body: [0.03, 0.27, 0.95], hi: [0.42, 0.97, 0.99] };
  const GREEN = { deep: [0.016, 0.098, 0.059], body: [0.059, 0.639, 0.212], hi: [0.643, 1, 0.675] };

  const rest = () => { const f = load("rows"); if (f.ready) cut(menu, f, restAt(row) + (calm.matches ? 1 : 0), sway(row)); };
  const plan = () => NAMES[row] === "system" ? SYSTEM : LAYERED.includes(NAMES[row]) ? DEEP : PAGE, layered = () => plan() !== PAGE;
  const onCard = () => state === "page" && layered() && stop >= CARDS[0] && stop <= CARDS[1];
  const go = (next, move, skip) => { stop = next; stopAt(menu, menu.live, plan().stops[stop], move, skip); tell(); wake(); };
  function direct(step) { // what the films do next
    if (menu.live && !menu.waiting) {
      const kind = menu.live.kind, t = time(menu), rows = films.rows?.ready;
      if (state === "midnight") {
        if (!flipped && t >= FLIP) { flipped = true; root.dataset.part = part; }
        if (over || t >= menu.live.video.duration - 0.5) { over = true; veil -= step / 0.45; if (veil <= 0) ended(); }
        else if (veil < 1) { veil = Math.min(1, veil + step / 0.3); if (veil === 1) light = { turn: 1, ring: -1 }; }
      } else if (kind === "open") {
        if (touring && t >= OPEN.end - 0.05) { touring = false; if (held || flood > 0.3) rest(); else shut(); }
        else if (!touring && state !== "desk" && t >= OPEN.rest + 0.1 && rows) rest();
        else if (!touring && t >= OPEN.step - 0.08) cut(menu, menu.live, OPEN.rest, null);
      } else if (kind === "rows") {
        // Another hour has another desktop behind the water.
        if (menu.live !== films.rows || menu.live.name !== file("rows")) { if (load("rows").ready) rest(); } else goOn(menu);
      } else if (leaving) {
        if (t >= plan().out + AWAY - 0.05) { leaving = false; rest(); }
      } else goOn(menu);
    }
    if (tower.live && !tower.waiting) {
      goOn(tower);
      if (riding && time(tower) >= TOWER.stops[floor].loop[0] + (floor ? 0.2 : 0)) { if (floor < TOWER.stops.length - 1) { floor++; stopAt(tower, tower.live, TOWER.stops[floor], true); } else riding = false; }
    }
    if (lock.live && !lock.waiting) {
      if (!opening) goOn(lock);
      else if (time(lock) >= lock.live.video.duration - 0.06) { halt(lock.live); if (opening !== "done") { opening = "done"; for (const f of told) f("opened"); } }
    }
  }
  // Loads the next scene before the water or the moon gives it free, as a still first.
  function scene(d, kind, s, p, start) {
    if (!d.on && !d.asked) { d.asked = true; still(s, p, kind + "-").then(i => { if (!d.on) { fill(T[d.a], i); d.on = true; wake(); } }, () => {}); }
    const f = load(kind);
    if (f.ready && d.live !== f) start(f);
  }
  function ended() { state = "desk"; veil = 1; over = false; flipped = true; root.dataset.part = part; light = { turn: 1, ring: -1 }; if (menu.live) halt(menu.live); menu.on = false; tell(); }

  function draw(now) {
    asked = false;
    if (!ready) return;
    const step = Math.min(0.1, (now - last) / 1000); last = now; clock += calm.matches ? 0 : step;
    const glide = (from, to) => calm.matches || Math.abs(to - from) < 0.002 ? to : from + (to - from) * (1 - Math.exp(-step * 9));
    flood = glide(flood, flooded()); drain = glide(drain, come(0)); hole = glide(hole, come(1));
    if (flood > 0 && !menu.on && !menu.waiting && state !== "midnight") under();
    if (flood > 0.35) scene(tower, "tower", tail(), "", f => stopAt(tower, f, TOWER.stops[floor]));
    if (drain > 0.35) scene(lock, "lock", light2(), tail(), f => { opening = false; cut(lock, f, 0, [0, PULSE]); });
    if (drain > 0.9 && !rode && tower.live && !tower.waiting) { rode = true; riding = !calm.matches; }
    if (hole < 0.02 && opening && lock.live) { opening = false; cut(lock, lock.live, 0, [0, PULSE], true); }
    if (place === "install") passed = true;
    if (passed && opening === "done" && place === "lock") { passed = opening = false; cut(lock, lock.live, 0, [0, PULSE]); for (const f of told) f(); }
    const covered = scenes[2].getBoundingClientRect().top < 1;
    [drain < 1 && (menu.on || menu.waiting), drain > 0 && hole < 1, hole > 0 && opening !== "done"].forEach((need, i) => {
      const f = decks[i].live; need &&= !covered;
      if (!f || decks[i].waiting || calm.matches) return;
      if (need && !f.playing) play(f); else if (!need && f.playing) halt(f);
    });
    direct(step);
    for (const d of decks) {
      if (d.live && !d.waiting && d.live.video.readyState >= 2) fill(T[d.a], d.live.video);
      if (d.fading) { d.fade -= step / 0.13; if (d.fade <= 0 || calm.matches) { d.fade = 0; d.fading = false; } }
    }
    if (light.ring >= 0) { light.ring += step; if (light.ring > 1.65) light.ring = -1; }
    else if (light.turn < 1 && !light.held) light.turn = calm.matches ? 1 : Math.min(1, light.turn + step * 1.1);
    const kind = menu.live?.kind, foaming = kind === "open" ? time(menu) : 9, paged = NAMES.includes(kind);
    let grown = 0;
    if (closing >= 0) {
      closing += step * 60;
      grown = 1 - (1 - clamp((1 + (closing - 1) / 3.1) / 11)) ** 2;
      if (closing >= 30) { closing = -1; state = "desk"; grown = 0; leaving = false; if (flood === 0) { if (menu.live) halt(menu.live); menu.on = false; } if (late) strike(); tell(); }
    }
    const listed = state !== "desk" || flood > 0;
    pan = calm.matches ? 1 : state === "menu" && foaming < 1 ? clamp((foaming - 0.05) / 0.45) : listed ? 1 : 0;

    const dry = clamp(1 - (flood - 0.05) / 0.13).toFixed(3);
    if (dry !== wet) box.style.setProperty("--dry", wet = dry);

    const S = SHAPES[shape], dw = box.clientWidth, dh = box.clientHeight;
    if (!fits) { canvas.width = Math.round(dw * scale); canvas.height = Math.round(dh * scale); fits = true; }
    gl.viewport(0, 0, canvas.width, canvas.height);
    NAMES_T.forEach((n, i) => { gl.activeTexture(gl.TEXTURE0 + i); gl.bindTexture(gl.TEXTURE_2D, T[n]); gl.uniform1i(u[n], i); });
    const mix4 = (a, b, k) => a.map((v, i) => v + (b[i] - v) * k);
    const a = camera("desk"), b = camera("menu"), t = time(menu);
    let cam = mix4(a, b, ease(pan)), dial = -1;
    if (state === "midnight") {
      const s = t - OPENS;
      cam = mix4(camera("dial"), a, ease(clamp(s / 1.5)));
      dial = s < 0 ? 0 : s > 1.65 ? 9 : (along(RING_A, s / 1.5) - .0999) / .88 * 1.25;
    } else if (paged) {
      // Upright windows turn from the list to the page while the game's wipe covers it, then to what moves on it.
      const at = state === "page" && !leaving && !menu.waiting ? 1 : 0;
      look = calm.matches ? at : clamp(look + (at ? step : -step) / 0.5);
      const second = clamp((stop ? 1 : 0) || (t - 1.3) / 0.6);
      let to = LOOK[row][0] + (LOOK[row][1] - LOOK[row][0]) * (calm.matches ? 1 : ease(second));
      // A card has what matters somewhere else than its list.
      if (layered()) { face = calm.matches ? +onCard() : clamp(face + (onCard() ? step : -step) / 0.5); to += (FACE[row] - to) * ease(face); }
      if (shape === "tall") cam = mix4(b, camera(to), ease(look));
    } else look = face = 0;
    gl.uniform2f(u.size, canvas.width, canvas.height); gl.uniform1f(u.aspect, dw / dh); gl.uniform1f(u.filmAspect, S.w / S.h);
    gl.uniform4f(u.deskCam, ...a); gl.uniform4f(u.filmCam, ...cam);
    gl.uniform3f(u.bar, S.bar / S.h, 1 - S.date / S.w, 0);
    // The card belongs to the list, so on a page it is there only until the wipe has covered it and after it has come back.
    const carded = !paged && state !== "midnight" || t < CARD[shape][row][0] || t > plan().out + CARD[shape][row][1];
    gl.uniform4f(u.cardBox, S.card[0] / S.w, S.card[1] / S.h, carded ? S.card[2] / S.w : 1e-6, S.card[3] / S.h);
    gl.uniform1f(u.cardOn, paged ? 0 : clamp((foaming - 0.75) / 0.1)); gl.uniform1f(u.foam, foaming < 0.1 ? 1 : 0);
    gl.uniform1f(u.turn, light.turn); gl.uniform1f(u.ringed, light.ring >= 0 ? 1 : 0);
    const s = light.ring / 1.5;
    gl.uniform2f(u.rings, (along(RING_A, s) - .0999) / .88 * 1.25 * Math.max(1, dw / dh / 1.7), s < .12 ? -1 : (along(RING_B, s - .12) - .0999) / .9 * 1.25 * Math.max(1, dw / dh / 1.7));
    const big = Math.max(1, dw / dh * 1080 / 1920);
    gl.uniform2f(u.close, closing >= 0 ? 1200 / 1080 * grown * big : 0, closing >= 0 ? 1650 / 1080 * grown * big : 0);
    gl.uniform1f(u.tall, shape === "tall" && b[2] < 0.93 && !paged ? 1 : 0);
    gl.uniform1f(u.time, clock); gl.uniform1f(u.flood, flood); gl.uniform1f(u.drain, tower.on ? drain : 0);
    gl.uniform1f(u.over, state === "desk" || !menu.on ? 0 : 1); gl.uniform1f(u.veil, state === "midnight" ? veil : 1); gl.uniform1f(u.dial, dial);
    gl.uniform1f(u.fade, menu.fade); gl.uniform1f(u.fadeT, tower.fade); gl.uniform1f(u.fadeL, lock.fade); gl.uniform1f(u.filmOn, menu.on ? 1 : 0);
    const tc = towerCam(), m = moonAt(tc), far = Math.hypot(Math.max(m[0], 1 - m[0]) * dw / dh, Math.max(m[1], 1 - m[1])) + 0.15;
    gl.uniform4f(u.towerCam, ...tc); gl.uniform4f(u.lockCam, ...lockCam());
    gl.uniform3f(u.moon, m[0], m[1], lock.on ? far * hole ** 1.6 : 0);
    for (const n of ["deep", "body", "hi"]) gl.uniform3fv(u[n], BLUE[n].map((v, i) => v + (GREEN[n][i] - v) * clamp(drain * 2.2)));
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    box.classList.add("drawn");
    world();
    // A machine that cannot keep up gets a coarser picture instead of a jerky one.
    slow = step > 0.045 ? slow + 1 : Math.max(0, slow - 1);
    if (slow > 40 && scale > 0.6) { scale = Math.max(0.6, scale * 0.75); slow = 0; fits = false; }
    const moving = decks.some(d => d.fading || d.waiting) || flood !== flooded() || drain !== come(0) || hole !== come(1);
    const busy = !covered && (menu.live && menu.on || light.ring >= 0 || light.turn < 1 || closing >= 0 || flood > 0 || flooded() > 0);
    if (busy && !calm.matches || moving) ask();
  }
  function ask() { if (program && !asked && seen && !document.hidden) { asked = true; requestAnimationFrame(draw); } }
  // After a rest the clock starts at the next picture, so nothing leaps.
  const wake = () => { if (!asked) last = performance.now(); ask(); };
  // Which scene fills the window. Between two scenes it is none, and no words stand there.
  let place = "desk";
  function world() {
    const at = flood < 0.05 ? "desk" : drain <= 0.01 && flood > 0.95 ? "sea" : drain > 0.97 && hole <= 0.01 ? "tower" : hole > 0.97 ? scenes[2].getBoundingClientRect().top > innerHeight * 0.45 ? "lock" : "install" : "";
    if (at !== place) { place = root.dataset.world = at; for (const f of told) f(); }
  }

  // Under water the menu is always there, whatever stands above it.
  function under() {
    const rows = load("rows");
    if (rows.ready) { pan = 1; rest(); }
  }
  const whenReady = (f, go) => { if (f.ready) go(); else f.video.addEventListener("canplay", go, { once: true }); };

  // Changes of state
  function open(tour) {
    if ((state === "menu" || state === "page") && closing < 0) return;
    if (state === "midnight" || late) { late = false; ended(); } // the hour has come all the same
    closing = -1;
    if (calm.matches) { whenReady(load("rows"), () => { rest(); state = "menu"; tell(); }); return; }
    const f = load("open");
    if (!tour) { load("rows"); row = 0; }
    touring = !!tour;
    whenReady(f, () => { if (state !== "desk" && state !== "closing" || films.open !== f) return; halt(f); menu.on = false; cut(menu, f, 0, null, true); state = "menu"; tell(); wake(); });
  }
  // The page of the chosen row, opened as the recording opens it.
  let wanted = 0, climbing = 0;
  function enter() {
    if (state === "page" && layered() && !onCard()) {
      // The second line of System is Config; the recording opens Shortcuts, so the cursor goes back up to it first.
      if (plan() === SYSTEM && stop === 1) { go(0); clearTimeout(climbing); climbing = setTimeout(() => { if (state === "page" && plan() === SYSTEM && stop === 0) enter(); }, 300); return; }
      if (stop === BACK && plan() === DEEP) go(CARDS[1], true, TURNED); else go(CARDS[0], true); return;
    }
    if (state === "page" || state === "midnight" || state === "closing" || state === "desk" && flood < 0.6) return;
    const want = ++wanted, chosen = row, f = load(NAMES[row]);
    touring = false; root.classList.toggle("loading", !f.ready);
    whenReady(f, () => {
      root.classList.remove("loading");
      if (want !== wanted || chosen !== row || films[NAMES[chosen]] !== f || state !== "menu" && flood < 0.6) return;
      stop = 0; look = 0; leaving = false; state = "page"; stopAt(menu, f, plan().stops[0], true); tell(); wake();
    });
  }
  function leave() {
    if (state !== "page") return;
    if (onCard()) { go(BACK, true, stop === CARDS[1] ? 0 : CLOSED); return; }
    wanted++; leaving = true; state = "menu"; stop = 0;
    if (calm.matches) { leaving = false; rest(); } else cut(menu, menu.live, plan().out, null);
    tell(); wake();
  }
  function shut(all) {
    touring = false; wanted++; root.classList.remove("loading");
    if (state === "midnight") { over = true; light = { turn: 1, ring: -1 }; wake(); return; }
    if (state === "page" && !all) { leave(); return; }
    if (state !== "menu" && state !== "page" || closing >= 0) return;
    if (calm.matches || !menu.on) { state = "desk"; if (flood === 0) menu.on = false; tell(); wake(); return; }
    closing = 0; state = "closing"; tell(); wake();
  }
  function choose(next, step) {
    touring = false; wanted++; root.classList.remove("loading");
    if (state === "page") { // the steps inside a page
      const [first, last] = !layered() ? [0, plan().stops.length - 1] : onCard() ? CARDS : [0, 1], n = last - first + 1;
      const next = stop > last ? plan() === SYSTEM ? last : first : first + (stop - first + (step || 1) + n) % n;
      go(next, step > 0 && next === stop + 1); return;
    }
    row = (next + ROWS) % ROWS; leaving = false;
    const f = load("rows");
    if (f.ready && (state === "menu" || flood > 0)) {
      const range = sway(row);
      if (calm.matches) cut(menu, f, restAt(row) + 1, range);
      else cut(menu, f, step > 0 && row ? downAt(row) : restAt(row), range);
    }
    for (const g of told) g();
    wake();
  }
  // One floor up or down the tower. Down begins where the recording is dark between two floors.
  function climb(step) {
    riding = false; rode = true;
    if (!tower.live) return;
    const n = TOWER.stops.length; floor = (floor + step + n) % n;
    const s = TOWER.stops[floor];
    if (calm.matches) stopAt(tower, tower.live, s); else cut(tower, tower.live, floor ? s.from + (step > 0 ? 0 : 0.32) : s.from, s.loop);
    wake();
  }
  function unlock() {
    if (opening === "done") { for (const f of told) f("opened"); return true; }
    if (opening) return false;
    passed = false;
    if (!lock.live || calm.matches) { for (const f of told) f("opened"); return true; }
    opening = true; cut(lock, lock.live, PULSE, null); for (const f of told) f(); wake();
    return true;
  }
  function strike() { late = over = false; veil = 0; state = "midnight"; menu.on = false; cut(menu, films.midnight, 0, null, true); }
  // Returns true while the picture changes the hour itself: the clocks strike, and the colours follow them.
  function hour(d) {
    const next = Hours.part(d.getHours());
    if (T && next !== part) fill(T.dateA, Hud.date);
    Hud.draw(d);
    if (!T) return false;
    fill(T.dateB, Hud.date); fill(T.cardT, Hud.card);
    if (next === part) { wake(); return !flipped; }
    const was = flipped && !late ? part : before; // what the window still shows
    if (state === "midnight") ended();
    late = false; flipped = true;
    light = { turn: 0, ring: -1, held: true };
    const strikes = next === "dark" && was !== "dark" && flood === 0 && ready && !calm.matches && films.midnight?.ready;
    part = next;
    if (state !== "desk" || flood > 0) shut(true);
    if (strikes) { before = was; flipped = false; late = true; if (state === "desk") { strike(); tell(); } } // an open menu closes first
    Promise.all([still(shape, was), still(shape, next)]).then(([a, b]) => {
      if (part !== next) return;
      fill(T.deskA, a); fill(T.deskB, b);
      if (late || state === "midnight") { if (veil === 1 && !late) light = { turn: 1, ring: -1 }; wake(); return; }
      light = { turn: 0, ring: -1 };
      if (!calm.matches && (next === "dark" || was === "dark")) light = { turn: 1, ring: 0 };
      if (calm.matches) light.turn = 1;
      wake();
    }, () => {});
    if (closing < 0) { if (menu.live?.kind === "open") { menu.live = null; menu.on = false; } drop("open"); }
    return strikes;
  }

  async function start() {
    const s = shape, image = await still(s, part);
    if (s !== shape) return;
    await Promise.all([document.fonts.load("800 44px BarlowUp"), document.fonts.load("600 16px Vietnam")]).catch(() => {});
    Hud.draw(Hours.now());
    if (!T) return;
    fill(T.dateA, Hud.date); fill(T.dateB, Hud.date); fill(T.cardT, Hud.card); fill(T.deskA, image); fill(T.deskB, image);
    light = { turn: 1, ring: -1 }; ready = true; fits = false; wake();
  }
  new ResizeObserver(() => {
    const next = Hours.shape();
    if (next !== shape) {
      shape = next; touring = riding = opening = leaving = false; closing = -1; veil = 1; over = late = false; flipped = true; root.dataset.part = part; wanted++;
      for (const d of decks) Object.assign(d, { live: null, loop: null, fade: 0, fading: false, waiting: false, on: false, asked: false });
      for (const k in films) drop(k);
      state = "desk"; tell(); start();
    } else { fits = false; wake(); }
    for (const f of told) f();
  }).observe(box);
  const pause = () => { for (const d of decks) if (d.live?.playing) halt(d.live); };
  new IntersectionObserver(e => { seen = e[0].isIntersecting; if (!seen) pause(); else wake(); }).observe(box);
  document.addEventListener("visibilitychange", () => { if (document.hidden) pause(); else wake(); });
  addEventListener("scroll", wake, { passive: true });
  calm.addEventListener("change", () => { if (calm.matches) pause(); wake(); });
  canvas.addEventListener("webglcontextlost", () => { ready = false; box.classList.remove("drawn"); root.classList.add("flat"); });

  return {
    works: !!program, start, open, shut, choose, enter, climb, unlock, hour,
    preload: kind => load(kind === "page" ? NAMES[row] : kind), still: p => still(shape, p),
    get state() { return state; }, get row() { return row; }, get flood() { return flooded(); }, get touring() { return touring; },
    get world() { return place; }, get drained() { return come(0); }, get floor() { return floor; }, get stop() { return stop; }, get card() { return onCard(); }, get unlocking() { return !!opening; },
    hold(v) { held = v; if (v && touring) { touring = false; load("rows"); } },
    listen(f) { told.push(f); },
    // Where a point of the game's 1920 x 1080 picture lies in the window.
    place(x, y) {
      const S = SHAPES[shape], [cx, cy, cw, ch] = camera("menu");
      return [((S.safe[0] + x * S.safe[2]) / S.w - cx) / cw * box.clientWidth, ((S.safe[1] + y * S.safe[2]) / S.h - cy) / ch * box.clientHeight, S.safe[2] / S.w / cw * box.clientWidth];
    },
    // The same for the lock screen, whose words hang on the left edge.
    lockPlace(x, y) {
      const [w, h, k] = shape === "wide" ? [1920, 1080, 1] : [1280, 1600, LOCK_K], [cx, cy, cw, ch] = lockCam();
      return [(x * k / w - cx) / cw * box.clientWidth, ((h / 2 + (y - 540) * k) / h - cy) / ch * box.clientHeight, k / w / cw * box.clientWidth];
    }
  };
})();
