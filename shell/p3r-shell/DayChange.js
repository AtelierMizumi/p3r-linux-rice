.pragma library
// Whether an unlock plays the day change. Pure: the caller reads and writes the mark, the date last shown.

/** The local day of `date`, as the mark stores it: YYYY-MM-DD. */
function key(date) {
    const two = n => String(n).padStart(2, "0");
    return date.getFullYear() + "-" + two(date.getMonth() + 1) + "-" + two(date.getDate());
}

/**
 * `play`: show the scene now. `mark`: store today as shown.
 * A day skipped over work is marked too, so the scene never surprises later. The Dark Hour still belongs to the night:
 * nothing is marked and the morning's unlock shows the new day.
 */
function decide(s) {
    const today = key(s.now);
    const shown = s.shown.trim();
    const visible = s.workspaces.filter(w => w.is_active).map(w => w.id);
    if (shown === today || s.darkHour || visible.length === 0)
        return { play: false, mark: false };
    // Without a readable mark, or with one from the future, there is no day to change from. Such dates sort as text.
    const earlier = /^\d{4}-\d{2}-\d{2}$/.test(shown) && shown < today;
    const busy = s.windows.some(w => visible.includes(w.workspace_id));
    return { play: earlier && !busy, mark: true };
}

// ---- the scene. Seconds from the first blue; places in a 1920x1080 frame, as in the approved sketch.
var T = { open: 0.47, move: 1.80, limit: 2.15, rip: 2.17, out: 3.40, wipe: 4.12, end: 4.67 };
var SLOPE = 0.2905; // of the band and the planes beside it
var WAIT_MS = 300;  // the lock never waits longer for the scene's first picture
var LIMIT_MS = 8000; // whatever happens, the scene is gone by then

function fromKey(text) {
    const m = /^(\d{4})-(\d{2})-(\d{2})$/.exec(text);
    return m ? new Date(Number(m[1]), Number(m[2]) - 1, Number(m[3]), 12) : null;
}
function addDays(date, n) {
    return new Date(date.getFullYear(), date.getMonth(), date.getDate() + n, 12);
}

function unit(v) {
    return Math.max(0, Math.min(1, v));
}
function mix(a, b, u) {
    return a + (b - a) * u;
}

/** Unreal's curve through `keys` of build-day-change.py: [time, value, cubic, tangent in, tangent out]. */
function curve(keys, t) {
    if (t <= keys[0][0])
        return keys[0][1];
    for (let i = 1; i < keys.length; i++) {
        if (t >= keys[i][0])
            continue;
        const a = keys[i - 1], b = keys[i], d = b[0] - a[0], u = (t - a[0]) / d, w = 1 - u;
        if (!a[2])
            return mix(a[1], b[1], u);
        return w * w * w * a[1] + 3 * w * w * u * (a[1] + a[4] * d / 3) + 3 * w * u * u * (b[1] - b[3] * d / 3) + u * u * u * b[1];
    }
    return keys[keys.length - 1][1];
}

/** Row k of the ladder at t (0 is yesterday, 1 today), or null while it is not on the screen. */
function row(k, t, C) {
    const o = t - T.open, out = t - T.out, late = k > 4; // the rows that only come in with the step
    const u = k - curve(C["1DaySpeed"][0], (t - T.move) * 0.6667 / 0.3667) + (1 - curve(C.DaysGroup_In[0], o - 0.03)) * 0.9;
    if (o < 0 || u < -4.5 || u > 5.6)
        return null;
    const s = o - 0.05 - (k + 3) * 0.0667;
    const z = out - 0.17 - (4 - k + curve(C["1DaySpeed"][0], (t - T.move) * 0.6667 / 0.3667)) * 0.067;
    const alpha = (late ? unit((t - T.move) / 0.1) : s < 0 ? 0 : unit(s / 0.2)) * (1 - unit(z / 0.13));
    if (alpha <= 0)
        return null;
    const near = Math.max(-1, Math.min(1, u)), e = 1 - Math.min(1, Math.abs(u)), drop = unit(z / 0.2) * 14;
    const x = 1098.5 + u * 168 + near * 103, y = 605 - u * 120 - near * 61;
    return {
        alpha: alpha, x: x, y: y, drop: drop, sel: unit(1.6 - Math.abs(u) * 3.2),
        big: late ? 1 : 1 + 0.45 * (1 - unit(s / 0.2)), rise: late ? 0 : 23 * (1 - unit(s / 0.2)),
        moonX: x + mix(240, 293, e), moonY: y + mix(110, 83, e) + drop
    };
}
