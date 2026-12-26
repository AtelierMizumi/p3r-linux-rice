.pragma library
// When the midnight scene plays and what it shows at each moment. Tested by shell/tests/midnight.test.mjs.
// The numbers are `var` so that importers see them. Scene time runs in seconds from the first darkening; the clocks flip at LEAD, which is the real 00:00:00.

var LEAD = 6.1;
var DIM_FROM = 1, CLOCKS_FROM = 1.5;
var REVEAL = LEAD + 3.18;
var END = LEAD + 5.9;
var RING_S = 1.65;
var CENTRE_X = .481, CENTRE_Y = .495; // the dial's hub, in screen sizes
var LAUNCH_MS = 12000; // before the flip: loading the clocks takes a moment
var TICK_MS = 16000; // a little more than the shell's slow tick
var FPS = 30;

function msToFlip(date) {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate() + 1).getTime() - date.getTime();
}

/** There is still time to load and to play from the beginning. */
function inTime(date) {
    const left = msToFlip(date);
    return left <= LAUNCH_MS + 500 && left >= (LEAD + 2) * 1000;
}

/** Milliseconds until the scene has to be started, or -1 when this tick is not the one to arm it. */
function launchDelay(date) {
    const left = msToFlip(date) - LAUNCH_MS;
    return left >= 0 && left <= TICK_MS ? left : -1;
}

/** No screen shows a window: work, a film or a game on any of them keeps the scene away. */
function desktopEmpty(workspaces, windows) {
    const shown = workspaces.filter(w => w.is_active).map(w => w.id);
    return shown.length > 0 && !windows.some(w => shown.indexOf(w.workspace_id) !== -1);
}

function mayPlay(s) {
    return s.darkHour && s.hasClock && !s.locked && !s.menuOpen && desktopEmpty(s.workspaces, s.windows);
}

function menuOpen(layersJson) {
    try {
        return JSON.parse(layersJson).some(l => l.namespace === "p3r-desktop");
    } catch (e) {
        return true;
    }
}

/** Fractional row of the pose table: the way in, then the way out from the moment the dial still stands. */
function frameAt(t, frames) {
    if (t < LEAD)
        return Math.max(0, Math.min(frames[0] - 1, (t - CLOCKS_FROM) * FPS));
    return frames[0] + Math.min(frames[1] - 1, Math.max(0, t - LEAD - 0.03 + 1.4) * FPS);
}

function clamp01(x) {
    return Math.max(0, Math.min(1, x));
}
function cover(t) {
    return clamp01((t - DIM_FROM) / 0.5);
}
function clockLight(t) {
    return clamp01((t - CLOCKS_FROM) / 0.4);
}
function green(t) {
    return clamp01((t - LEAD) / 0.2);
}

// The game's own growth of its two message rings, [time, size], from the DayChange tables.
const RING_A = [[0, .0999], [.0333, .0999], [.3472, .8662], [.5667, .9359], [.9667, .9865]];
const RING_B = [[0, .0999], [.0333, .0999], [.3802, .8114], [.5667, .8912], [1, 1]];
function along(keys, t) {
    for (let i = 1; i < keys.length; i++) {
        if (t <= keys[i][0]) {
            const f = clamp01((t - keys[i - 1][0]) / (keys[i][0] - keys[i - 1][0]));
            return keys[i - 1][1] + (keys[i][1] - keys[i - 1][1]) * f * f * (3 - 2 * f);
        }
    }
    return keys[keys.length - 1][1];
}

/** Radii of both rings `s` seconds after the reveal, in screen heights; -1 is no ring, 9 is past every corner. */
function rings(s) {
    if (s < 0)
        return [-1, -1];
    if (s >= RING_S)
        return [9, -1];
    const u = s / 1.5;
    return [(along(RING_A, u) - .0999) / .88 * 1.25, u < .12 ? -1 : (along(RING_B, u - .12) - .0999) / .9 * 1.25];
}

function bend(s) {
    return s < 0 ? 0 : .05 * clamp01(1 - s / RING_S);
}
