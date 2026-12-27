.pragma library
// The floors of the Space screen: every workspace as a floor of one tower. Pure: SpaceScreen.qml keeps the choice.

var SHOWN = 8; // rows of the list, as many as the game shows
var MONTH = 29.53;

/** Where a window stands on its floor: left to right, top to bottom, floating ones last. */
function place(win) {
    const at = !win.is_floating && win.layout && win.layout.pos_in_scrolling_layout;
    return at ? at[0] * 1000 + at[1] : 1e9 + win.id;
}

/**
 * The floors, lowest first. Each screen is a block of the tower, in the order of `outputs`; screens missing there come
 * after them by name. `front` is the place of the window that names the floor.
 */
function floors(workspaces, windows, outputs) {
    const order = Array.from(outputs || []);
    const on = Array.from(workspaces || []).filter(w => w.output);
    for (const name of on.map(w => w.output).sort())
        if (order.indexOf(name) < 0) order.push(name);
    const used = order.filter(name => on.some(w => w.output === name));
    on.sort((a, b) => used.indexOf(a.output) - used.indexOf(b.output) || a.idx - b.idx);
    return on.map(w => {
        const there = Array.from(windows || []).filter(v => v.workspace_id === w.id);
        const front = there.find(v => v.id === w.active_window_id) || there[0]; // the same choice as Hud.frontWindow
        const mine = there.slice().sort((a, b) => place(a) - place(b));
        return {
            id: w.id, number: w.idx, block: used.indexOf(w.output) + 1, output: w.output, here: !!w.is_focused,
            calls: !!w.is_urgent || mine.some(v => v.is_urgent),
            windows: mine, front: Math.max(0, mine.indexOf(front))
        };
    });
}

/** The place of floor `id`; when it is gone, the floor you stand on. -1 without floors. */
function at(floors, id) {
    const i = floors.findIndex(f => f.id === id);
    return i >= 0 ? i : floors.length ? Math.max(0, floors.findIndex(f => f.here)) : -1;
}

/** The floor `by` steps up, going round at both ends. */
function step(floors, id, by) {
    const n = floors.length;
    return n ? floors[(((at(floors, id) + by) % n) + n) % n].id : -1;
}

/** The lowest row shown, moved from `first` only as far as `chosen` needs. */
function firstShown(first, chosen, count) {
    return Math.max(0, Math.min(Math.min(Math.max(first, chosen - SHOWN + 1), chosen), count - SHOWN));
}

/** How high up the tower floor `i` lies, from 0 to 1. */
function climb(i, count) {
    return count > 1 ? i / (count - 1) : 0;
}

/** Which of the game's shadows lies on the moon: 0 none at full moon, 1 to 7, 8 no light at all. Waning ones are mirrored. */
function moonShade(phase) {
    const days = Math.abs(phase - 0.5) * MONTH;
    return { picture: Math.min(8, Math.round(days * 16 / MONTH)), flip: phase > 0.5 };
}

/** Whether the game's font has every letter of the text. */
function gameLetters(text) {
    return /^[\u0020-\u007e\u00a0-\u00ff\u2013\u2014\u2018\u2019\u201c\u201d\u2026]*$/.test(text);
}

/** The command that takes you to a floor, and to its window number `win` when there is one. */
function travel(floor, win) {
    const w = floor.windows[win];
    return w ? ["niri", "msg", "action", "focus-window", "--id", "" + w.id]
        : ["sh", "-c", "niri msg action focus-monitor \"$1\"; niri msg action focus-workspace \"$2\"", "sh", floor.output, "" + floor.number];
}
