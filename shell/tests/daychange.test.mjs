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
