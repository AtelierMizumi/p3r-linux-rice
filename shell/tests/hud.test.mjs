// Run: node --test shell/tests/
import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const H = load("Hud.js");
const at = (y, m, d, h = 12, min = 0) => new Date(y, m - 1, d, h, min);

test("the moon follows the sky", () => {
  // Full moon 2026-12-24 01:28 UTC, new moon 2027-01-07 20:24 UTC.
  assert.ok(Math.abs(H.moonFraction(new Date("2026-12-24T01:28Z")) - 0.5) < 0.025);
  const n = H.moonFraction(new Date("2027-01-07T20:24Z"));
  assert.ok(Math.min(n, 1 - n) < 0.025, String(n));
  assert.equal(H.daysToFullMoon(new Date("2026-12-22T12:00Z")), 2);
  assert.equal(H.daysToFullMoon(new Date("2026-12-24T01:00Z")), 0);
});

test("periods of the day", () => {
  const p = h => H.period(at(2026, 12, 22, h)).key;
  assert.deepEqual([0, 1, 5, 6, 16, 17, 21, 22, 23].map(p),
    ["dark", "night", "night", "day", "day", "evening", "evening", "night", "night"]);
  assert.equal(H.period(at(2026, 12, 22, 0, 59)).key, "dark");
  assert.equal(H.period(at(2026, 12, 22, 0), false).key, "night", "Dark Hour can be switched off");
});

test("the word behind the date is the kind of day", () => {
  assert.equal(H.dayWord(at(2026, 12, 22)), "WEEKDAY");
  assert.equal(H.dayWord(at(2026, 12, 26)), "WEEKEND");
  assert.equal(H.dayWord(at(2026, 9, 2)), "HOLIDAY");
  assert.equal(H.dayWord(at(2026, 12, 22, 0)), "DARK HOUR");
});

test("small text is readable in every palette", () => {
  const lum = c => { const v = [1, 3, 5].map(i => parseInt(c.slice(i, i + 2), 16) / 255).map(x => x <= .03928 ? x / 12.92 : ((x + .055) / 1.055) ** 2.4); return .2126 * v[0] + .7152 * v[1] + .0722 * v[2]; };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + .05) / (y + .05); };
  for (const key of ["day", "evening", "night", "dark"]) {
    const p = H.palette(key);
    for (const [fg, bg] of [["hi", "strip"], ["dim", "strip"], ["hi", "body"], ["rim", "body"], ["hi", "mid"]])
      assert.ok(ratio(p[fg], p[bg]) >= 4.5, `${key}: ${fg} on ${bg} is ${ratio(p[fg], p[bg]).toFixed(2)}`);
    assert.ok(ratio("#ffffff", p.red) >= 3.8, `${key}: count badge`);
  }
});

test("load is read as the difference of two samples", () => {
  const a = "cpu  100 0 100 800 0 0 0 0 0 0\ncpu0 1 1 1 1\n", b = "cpu  190 0 100 810 0 0 0 0 0 0\n";
  assert.equal(H.cpuPercent(a, b), 90);
  assert.equal(H.cpuPercent("", b), -1, "no first sample yet");
  assert.equal(H.cpuPercent(b, b), 0);
  assert.equal(H.memPercent("MemTotal: 1000 kB\nMemFree: 1 kB\nMemAvailable:  250 kB\n"), 75);
  assert.equal(H.memPercent("nonsense"), -1);
});

test("a vital shouts only when something is wrong", () => {
  assert.equal(H.vitalState("cpu", 89, false), "ok");
  assert.equal(H.vitalState("cpu", 90, false), "danger");
  assert.equal(H.vitalState("battery", 20, false), "danger");
  assert.equal(H.vitalState("battery", 20, true), "ok", "charging");
  assert.equal(H.vitalState("battery", 21, false), "ok");
});
