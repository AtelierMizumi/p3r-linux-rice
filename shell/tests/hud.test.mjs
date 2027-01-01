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

test("the typing language is named, Japanese is not called Vietnamese", () => {
  assert.deepEqual(["keyboard-us", "lotus", "unikey", "anthy", "mozc", "pinyin", ""].map(n => H.imeLabel(n)),
    ["EN", "VI", "VI", "JA", "JA", "PIN", "EN"]);
});

test("the typing card lists the languages of the group in use, in the owner's order", () => {
  const profile = `[Groups/0]
# Group Name
Name=Default
Default Layout=us
DefaultIM=lotus

[Groups/0/Items/0]
Name=keyboard-us
Layout=

[Groups/0/Items/1]
Name=lotus

[Groups/0/Items/2]
Name=anthy

[Groups/1]
Name=Other

[Groups/1/Items/0]
Name=mozc

[GroupOrder]
0=Default
`;
  const list = (text, now) => Array.from(H.imeItems(text, now));
  assert.deepEqual(list(profile, "lotus"), ["keyboard-us", "lotus", "anthy"]);
  assert.deepEqual(list(profile, "mozc"), ["mozc"]);
  assert.deepEqual(list(profile, "pinyin"), ["pinyin"], "never shows a list without the language in use");
  assert.deepEqual(list("", "lotus"), ["lotus"]);
  assert.deepEqual(list(undefined, ""), ["keyboard-us"]);
});

test("a typing language is written in its own words", () => {
  assert.deepEqual(["keyboard-us", "lotus", "anthy", "pinyin"].map(n => H.imeName(n)),
    ["English", "Tiếng Việt", "日本語", "pinyin"]);
});

test("the word behind the date stands whole inside the strip", () => {
  const tall = 103, k = 1 - H.DATE_SHRINK, strip = 56; // the tallest word picture, from its first row
  const [y, size] = H.wordPlace(1);
  const top = (y - H.DATE_LIFT) * k, bottom = (y + tall * size - H.DATE_LIFT) * k;
  assert.ok(top >= 2 && bottom <= strip - 2, `${top} to ${bottom}`);
  assert.deepEqual(Array.from(H.wordPlace(0)), [-2, 1, 1], "the game's own place on the bare desktop");
  // In the game the word reaches from left of the date to the edge of the screen. Made lower for the strip it keeps
  // that width: narrower it hides its first letter behind the date and looks pushed to the right.
  assert.equal(H.wordPlace(1)[2], 1);
});

test("inside the strip the water ends as far left of every word", () => {
  // Widths of the word pictures; where the clock begins is far enough to the right not to matter.
  const wide = { "HOLIDAY": 539, "WEEKDAY": 565, "WEEKEND": 557, "DARK HOUR": 583 };
  const left = (w, clock) => H.waterLeft(w, wide[w], clock);
  const bare = w => 600 - wide[w] + H.WORD_START[w] - left(w, 300);
  assert.equal(left("WEEKDAY", 300), 17, "the weekday stays as it is");
  for (const w of Object.keys(wide))
    assert.ok(Math.abs(bare(w) - 45) <= 17, `${w}: ${bare(w)}`);
  assert.ok(left("HOLIDAY", 300) > 70, "a shorter word has less water");
  assert.ok(left("HOLIDAY", 60) <= 44, "the clock never stands outside it");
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

test("the bar gives way only where the desktop shows", () => {
  const ws = [{ id: 1, output: "A", is_active: true }, { id: 2, output: "A", is_active: false }, { id: 3, output: "B", is_active: true }];
  assert.equal(H.outputEmpty(ws, [{ workspace_id: 2 }, { workspace_id: 3 }], "A"), true, "a window on a hidden floor does not count");
  assert.equal(H.outputEmpty(ws, [{ workspace_id: 2 }, { workspace_id: 3 }], "B"), false, "each screen for itself");
  assert.equal(H.outputEmpty([], [], "A"), false, "nothing known yet: stay the plain bar");
});

test("the part of the day has the game's names", () => {
  const p = (h, d = 22) => H.partOfDay(at(2026, 12, d, h));
  assert.deepEqual([0, 1, 5, 8, 11, 13, 17, 22].map(h => p(h)),
    ["DarkHour", "LateNight", "EarlyMorning", "Morning", "LunchTime", "Afternoon", "Evening", "LateNight"]);
  assert.equal(p(14, 26), "Daytime", "no lessons at the weekend");
  assert.equal(H.partOfDay(at(2026, 9, 2, 10)), "Daytime", "nor on a holiday");
  assert.equal(H.partOfDay(at(2026, 12, 22, 0), false), "LateNight");
});

test("the moon picture follows the phase", () => {
  assert.equal(H.moonPicture(0.5), 14, "full");
  assert.equal(H.moonPicture(0), 29, "new");
  assert.equal(H.moonPicture(0.999), 29, "new again");
  assert.equal(H.moonPicture(0.04), 0, "first sliver");
  for (let f = 0; f < 1; f += 0.01)
    assert.ok(H.moonPicture(f) >= 0 && H.moonPicture(f) <= 29);
});

test("the water stands highest at the new moon", () => {
  assert.equal(H.waterLevel(0.5), 0);
  assert.equal(H.waterLevel(0), 1);
  assert.ok(Math.abs(H.waterLevel(0.8) - 0.6) < 1e-9);
});

test("the waves run at the game's speeds and never jump", () => {
  const d = H.waveDrift(10);
  [0.9, 0.4, 0.4, 0.4].forEach((x, i) => assert.ok(Math.abs(d[i] - x) < 1e-9, "wave " + i));
  // After a week the shader still gets small numbers: float precision would otherwise make the water stutter.
  assert.ok(H.waveDrift(7 * 86400).every(x => x >= 0 && x < 1));
});

test("floor numbers use the game's digits", () => {
  assert.deepEqual([...H.floorDigits(16)].map(d => d.name), ["1", "6"]);
  const [one, six] = H.floorDigits(16);
  assert.ok(one.x === 0 && six.x > 0 && six.x < 100, "set close together");
  assert.equal(H.floorDigits(3).length, 1);
});

test("a floor is called after the window in front on it, never after its own name", () => {
  const windows = [{ id: 7, workspace_id: 3, app_id: "com.anthropic.Claude" }, { id: 6, workspace_id: 3, app_id: "antigravity-app" }, { id: 9, workspace_id: 4, app_id: "kitty" }];
  const games = { id: 3, name: "games", active_window_id: 7 };
  assert.equal(H.frontWindow(games, windows).id, 7);
  assert.equal(H.frontWindow({ ...games, active_window_id: 6 }, windows).id, 6);
  assert.equal(H.frontWindow({ ...games, active_window_id: null }, windows).id, 7, "niri has not named one yet: any window there");
  assert.equal(H.frontWindow({ id: 3, name: "games", active_window_id: 9 }, windows).id, 7, "a window that has moved to another floor");
  assert.equal(H.frontWindow({ id: 5, name: "steam", active_window_id: null }, windows), null);
});

test("a program has the name its menu entry gives it, or the best its id has", () => {
  assert.equal(H.programName({ app_id: "zen" }, "Zen Browser"), "Zen Browser");
  assert.equal(H.programName({ app_id: "com.discord.libdiscord" }, ""), "Discord");
  assert.equal(H.programName({ app_id: "com.anthropic.Claude" }, ""), "Claude");
  assert.equal(H.programName({ app_id: "antigravity-app" }, ""), "Antigravity");
  assert.equal(H.programName({ app_id: "org.kde.dolphin" }, ""), "Dolphin");
  assert.equal(H.programName({ app_id: "zalux-r" }, ""), "Zalux r");
  assert.equal(H.programName({ app_id: "steam_app_620", title: "Portal 2" }, ""), "Portal 2", "a game of Steam has a number for an id");
  assert.equal(H.programName({ app_id: "", title: "Portal 2" }, ""), "Portal 2");
  assert.equal(H.programName({ app_id: "steam_app_620", title: "" }, ""), "Steam app 620");
  assert.equal(H.programName({ app_id: null, title: null }, ""), "");
  assert.equal(H.programName(null, ""), "", "an empty floor is only a number");
});

test("the names of the other floors share what the readings leave free", () => {
  assert.equal(H.floorRoom(2000, 300, 2), 170, "never wider than a name needs to be");
  assert.equal(H.floorRoom(1000, 300, 4), 145);
  assert.equal(H.floorRoom(700, 300, 4), 0, "too narrow for a name: only the number");
  assert.equal(H.floorRoom(1000, 300, 0), 170);
  for (const n of [1, 2, 4, 8]) for (let end = 300; end < 2400; end += 50) {
    const room = H.floorRoom(end, 300, n);
    assert.ok(room === 0 || 300 + n * (room + 30) <= end, `${n} floors, ${end}`);
  }
});
