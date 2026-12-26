import test from "node:test";
import assert from "node:assert";
import { load } from "./load.mjs";
const D = load("DayChange.js");

const front = { id: 1, is_active: true }, back = { id: 2, is_active: false };
const at = (over = {}) => D.decide({ shown: "2026-12-26", now: new Date(2026, 11, 27, 7, 30), darkHour: false, workspaces: [front, back], windows: [], ...over });

const cases = [
  ["the first unlock of a day, empty desktop", {}, true, true],
  ["already shown today", { shown: "2026-12-27" }, false, false],
  ["never shown", { shown: "" }, false, true],
  ["an unreadable mark", { shown: "garbage" }, false, true],
  ["the clock went back", { shown: "2026-12-28" }, false, true],
  ["a window on a visible workspace", { windows: [{ workspace_id: 1 }] }, false, true],
  ["a window on a hidden workspace", { windows: [{ workspace_id: 2 }] }, true, true],
  ["the Dark Hour belongs to the night before", { darkHour: true, now: new Date(2026, 11, 27, 0, 20) }, false, false],
  ["a week away", { shown: "2026-12-20" }, true, true],
  ["over the new year", { shown: "2026-12-31", now: new Date(2027, 0, 1, 8, 0) }, true, true],
  ["screens not known yet: the next unlock decides", { workspaces: [] }, false, false],
  ["a film on the other screen", { workspaces: [front, { id: 2, is_active: true }], windows: [{ workspace_id: 2 }] }, false, true],
  ["never shown, in the Dark Hour", { shown: "", darkHour: true }, false, false],
  ["a mark with its line end", { shown: "2026-12-26\n" }, true, true],
];
for (const [name, over, play, mark] of cases)
  test(name, () => {
    const d = at(over);
    assert.strictEqual(d.play, play, "play");
    assert.strictEqual(d.mark, mark, "mark");
  });

test("the key is the local day", () => {
  assert.strictEqual(D.key(new Date(2026, 0, 5, 0, 1)), "2026-01-05");
  assert.strictEqual(D.key(new Date(2026, 11, 31, 23, 59)), "2026-12-31");
});

test("curves: ends hold, straight keys run straight, cubic keys follow the tangents", () => {
  const line = [[0, 1, false, 0, 0], [2, 3, false, 0, 0]], ease = [[0, 0, true, 0, 0], [1, 1, false, 0, 0]];
  assert.strictEqual(D.curve(line, -1), 1);
  assert.strictEqual(D.curve(line, 9), 3);
  assert.strictEqual(D.curve(line, 1), 2);
  assert.ok(Math.abs(D.curve(ease, 0.25) - 0.15625) < 1e-9);
});

const flat = v => [[[0, v, false, 0, 0]], [[0, v, false, 0, 0]], [[0, v, false, 0, 0]]];
const C = { "1DaySpeed": [[[0, 0, false, 0, 0], [0.6667, 1, false, 0, 0]]], Day_In: flat(1), DaysGroup_In: flat(1) };
test("the ladder steps from yesterday to today and leaves", () => {
  const chosen = t => [...Array(12).keys()].map(i => i - 5).map(k => [k, D.row(k, t, C)]).filter(([, r]) => r && r.sel > 0.99).map(([k]) => k);
  assert.deepEqual(chosen(D.T.move - 0.05), [0]);
  assert.deepEqual(chosen(D.T.move + 0.6), [1]);
  assert.deepEqual([...Array(12).keys()].map(i => D.row(i - 5, D.T.wipe + 0.1, C)).filter(r => r && r.alpha > 0.01 && r.y < 1080), []);
});
test("it is over before the shell's hard limit", () => assert.ok(D.T.end < 5 && D.LIMIT_MS === 8000 && D.WAIT_MS === 300));
test("a day is read from its key as a local noon", () => {
  assert.strictEqual(D.key(D.fromKey("2026-12-27")), "2026-12-27");
  assert.strictEqual(D.fromKey("nonsense"), null);
  assert.strictEqual(D.key(D.addDays(D.fromKey("2026-12-31"), 1)), "2027-01-01");
});
