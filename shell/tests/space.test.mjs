import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";

const Space = load("Space.js");
const ws = (id, idx, output, more = {}) => ({ id, idx, output, is_active: false, is_focused: false, is_urgent: false, active_window_id: null, ...more });
const win = (id, workspace_id, col, row = 1, more = {}) => ({ id, workspace_id, is_urgent: false, is_floating: false, layout: { pos_in_scrolling_layout: [col, row] }, ...more });
const two = [ws(9, 2, "HDMI"), ws(1, 1, "eDP", { is_focused: true, active_window_id: 11 }), ws(8, 1, "HDMI"), ws(2, 2, "eDP")];

test("the tower goes up through the floors of one screen, then the next", () => {
    const f = Space.floors(two, [], ["eDP", "HDMI"]);
    assert.deepEqual(Array.from(f, x => [x.id, x.number, x.block]), [[1, 1, 1], [2, 2, 1], [8, 1, 2], [9, 2, 2]]);
    assert.deepEqual(Array.from(f, x => x.here), [true, false, false, false]);
});

test("a screen Quickshell does not name yet still gets its block, and a floor without a screen is left out", () => {
    const f = Space.floors([...two, ws(5, 1, null)], [], ["eDP"]);
    assert.deepEqual(Array.from(f, x => x.block), [1, 1, 2, 2]);
});

test("windows stand from left to right, floating ones last", () => {
    const wins = [win(12, 1, 2), win(13, 1, 1, 2), win(11, 1, 1), win(14, 1, 1, 1, { is_floating: true, layout: { pos_in_scrolling_layout: null } }), win(20, 2, 1)];
    const f = Space.floors(two, wins, ["eDP", "HDMI"]);
    assert.deepEqual(Array.from(f[0].windows, w => w.id), [11, 13, 12, 14]);
    assert.equal(f[0].front, 0, "the window in front is the one shown first");
    assert.equal(f[2].windows.length, 0);
});

test("the bar and the tower name a floor after the same window", () => {
    const Hud = load("Hud.js");
    const wins = [win(12, 1, 2), win(11, 1, 1), win(14, 1, 1, 1, { is_floating: true })];
    for (const active of [11, 12, 14, null, 99]) {
        const floor = ws(1, 1, "eDP", { active_window_id: active });
        const [f] = Space.floors([floor], wins, ["eDP"]);
        assert.equal(f.windows[f.front].id, Hud.frontWindow(floor, wins).id, `active ${active}`);
    }
});

test("a floor calls when niri or one of its windows says so", () => {
    const f = Space.floors([ws(1, 1, "a", { is_urgent: true }), ws(2, 2, "a"), ws(3, 3, "a")], [win(5, 2, 1, 1, { is_urgent: true })], ["a"]);
    assert.deepEqual(Array.from(f, x => x.calls), [true, true, false]);
});

test("the choice goes round from the ground to the top", () => {
    const f = Space.floors(two, [], ["eDP", "HDMI"]);
    assert.equal(Space.step(f, 1, -1), 9);
    assert.equal(Space.step(f, 9, 1), 1);
    assert.equal(Space.step(f, 1, 1), 2);
    assert.equal(Space.step([], 1, 1), -1);
});

test("a floor that niri took away hands the choice to where you stand", () => {
    const f = Space.floors(two, [], ["eDP", "HDMI"]);
    assert.equal(Space.at(f, 8), 2);
    assert.equal(Space.at(f, 77), 0);
    assert.equal(Space.at([], 77), -1);
});

test("eight rows are shown and the chosen one is always among them", () => {
    for (const n of [1, 5, 8, 9, 20]) {
        let first = 0;
        for (const i of [...Array(n).keys(), ...Array(n).keys()].concat([...Array(n).keys()].reverse())) {
            first = Space.firstShown(first, i, n);
            assert.ok(first >= 0 && first <= Math.max(0, n - 8), `${n} floors, first ${first}`);
            assert.ok(i >= first && i < first + 8, `${i} of ${n} is shown from ${first}`);
        }
    }
});

test("the view climbs from the foot of the tower to its top", () => {
    assert.equal(Space.climb(0, 5), 0);
    assert.equal(Space.climb(4, 5), 1);
    assert.equal(Space.climb(2, 5), 0.5);
    assert.equal(Space.climb(0, 1), 0);
});

test("the shadow on the moon follows the days to the full moon", () => {
    assert.deepEqual({ ...Space.moonShade(0.5) }, { picture: 0, flip: false });
    assert.deepEqual({ ...Space.moonShade(0.5 - 2 / 29.53) }, { picture: 1, flip: false }, "two days before, as in the footage");
    assert.deepEqual({ ...Space.moonShade(0.5 + 2 / 29.53) }, { picture: 1, flip: true });
    assert.equal(Space.moonShade(0.01).picture, 8);
    assert.equal(Space.moonShade(0.99).picture, 8);
    assert.deepEqual({ ...Space.moonShade(0.25) }, { picture: 4, flip: false });
});

test("only names the game's letters can write are set in them", () => {
    assert.ok(Space.gameLetters("Zen Browser 2.0 - (new)"));
    assert.ok(!Space.gameLetters("Tiếng Việt"));
    assert.ok(!Space.gameLetters("日本語"));
});

test("travelling names the window, or the floor when nothing stands there", () => {
    const f = Space.floors(two, [win(11, 1, 1), win(12, 1, 2)], ["eDP", "HDMI"]);
    assert.deepEqual(Array.from(Space.travel(f[0], 1)), ["niri", "msg", "action", "focus-window", "--id", "12"]);
    const empty = Array.from(Space.travel(f[3], 0));
    assert.deepEqual(empty.slice(-2), ["HDMI", "2"]);
    assert.ok(empty.join(" ").includes("focus-monitor") && empty.join(" ").includes("focus-workspace"));
});
