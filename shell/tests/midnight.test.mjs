import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const M = load("Midnight.js");
const at = (h, m, s) => new Date(2026, 11, 26, h, m, s);
const free = { darkHour: true, hasClock: true, locked: false, menuOpen: false, workspaces: [{ id: 1, is_active: true }, { id: 2, is_active: false }], windows: [] };

test("the flip is the next local midnight", () => {
  assert.equal(M.msToFlip(at(23, 59, 50)), 10000);
  assert.equal(M.msToFlip(at(0, 0, 0)), 86400000);
});

test("the start is armed only shortly before", () => {
  assert.equal(M.launchDelay(at(23, 59, 40)), 20000 - M.LAUNCH_MS);
  assert.equal(M.launchDelay(at(22, 0, 0)), -1);
  assert.equal(M.launchDelay(at(23, 59, 55)), -1, "too late to load and play from the beginning");
  assert.equal(M.launchDelay(at(0, 0, 3)), -1, "woke up after midnight");
});

test("a timer that fires late, after sleep, plays nothing", () => {
  assert.equal(M.inTime(at(23, 59, 48)), true);
  assert.equal(M.inTime(at(23, 59, 56)), false);
  assert.equal(M.inTime(at(0, 40, 0)), false);
});

test("it plays only over an empty desktop", () => {
  assert.equal(M.mayPlay(free), true);
  for (const no of [{ darkHour: false }, { hasClock: false }, { locked: true }, { menuOpen: true }, { windows: [{ workspace_id: 1 }] }])
    assert.equal(M.mayPlay({ ...free, ...no }), false, JSON.stringify(no));
  assert.equal(M.mayPlay({ ...free, windows: [{ workspace_id: 2 }] }), true, "a window on a hidden workspace");
  assert.equal(M.mayPlay({ ...free, workspaces: [{ id: 1, is_active: true }, { id: 2, is_active: true }], windows: [{ workspace_id: 2 }] }), false, "a film on the other screen");
  assert.equal(M.mayPlay({ ...free, workspaces: [] }), false, "nothing known yet");
});

test("the open menu is found among the layers", () => {
  assert.equal(M.menuOpen('[{"namespace":"p3r-hud"},{"namespace":"p3r-desktop"}]'), true);
  assert.equal(M.menuOpen('[{"namespace":"p3r-hud"}]'), false);
  assert.equal(M.menuOpen("broken"), true, "in doubt stay out of the way");
});

test("the clock shows the approved poses", () => {
  const f = t => M.frameAt(t, [140, 210]);
  assert.equal(f(0), 0);
  assert.ok(Math.abs(f(M.LEAD - 0.01) - 137.7) < 0.01);
  assert.ok(Math.abs(f(M.LEAD + 0.03) - (140 + 42)) < 0.01, "the way out begins where the dial still stands");
  assert.equal(f(60), 349);
});

test("rings start after the flip, grow and leave the screen", () => {
  assert.deepEqual(Array.from(M.rings(-0.1)), [-1, -1]);
  const r = [0.2, 0.6, 1.2].map(s => M.rings(s)[0]);
  assert.ok(r[0] > 0 && r[0] < r[1] && r[1] < r[2]);
  assert.ok(M.rings(M.RING_S)[0] > 1.03, "past the corners of a 16:9 screen");
  assert.equal(M.bend(M.RING_S), 0);
});

test("programs get real paths: Quickshell's resolved URLs are qs:@/ addresses nothing else can open", async () => {
  const { readdirSync, readFileSync } = await import("node:fs");
  const dir = new URL("../p3r-shell/", import.meta.url);
  for (const f of readdirSync(dir).filter(f => f.endsWith(".qml")))
    assert.doesNotMatch(readFileSync(new URL(f, dir), "utf8"), /resolvedUrl\([^)]*\)\.toString\(\)/, f);
});
