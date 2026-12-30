// Run: node --test shell/tests/
import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const H = load("Hud.js"), plain = v => JSON.parse(JSON.stringify(v));
const p = (dbusName, isPlaying, o = {}) => ({ dbusName, isPlaying, canControl: true, trackTitle: "Color Your Night", trackArtist: "Lotus Juice", identity: "Player", position: 30, length: 120, lengthSupported: true, ...o });

test("the keys go to what is playing, else to what they went to last", () => {
  const a = p("a", false), b = p("b", true), c = p("c", false);
  assert.equal(H.pickPlayer([a, b, c], "c"), b);
  assert.equal(H.pickPlayer([a, c], "c"), c);
  assert.equal(H.pickPlayer([a, c], "gone"), a);
  assert.equal(H.pickPlayer([p("x", true, { canControl: false }), a], ""), a);
  assert.equal(H.pickPlayer([], ""), null);
});

test("the card says what plays, and says so when nothing does", () => {
  assert.deepEqual(plain(H.playerCard(p("a", true))), { title: "Color Your Night, Lotus Juice", value: "PLAYING", part: 0.25 });
  assert.deepEqual(plain(H.playerCard(p("a", false, { trackArtist: "", lengthSupported: false }))), { title: "Color Your Night", value: "PAUSED", part: 0 });
  assert.equal(H.playerCard(p("a", true, { trackTitle: "", trackArtist: "" })).title, "Player");
  assert.deepEqual(plain(H.playerCard(null)), { title: "Nothing to play", value: "", part: 0 });
});

test("an empty battery is told at 20, 10 and 5, once each", () => {
  let said = 100;
  const told = [];
  for (const pct of [30, 20, 19, 15, 10, 9, 5, 4]) {
    const s = H.batteryStep(said, pct, true);
    said = s.said;
    if (s.tell) told.push([pct, s.urgent]);
  }
  assert.deepEqual(told, [[20, false], [10, true], [5, true]]);
});

test("a charger starts the count again, a machine without a battery is never warned", () => {
  assert.equal(H.batteryStep(5, 6, false).said, 100);
  assert.equal(H.batteryStep(100, -1, true).tell, false);
  // Unplugged at 7 %: one message, not two.
  const s = H.batteryStep(100, 7, true);
  assert.deepEqual([s.tell, s.said], [true, 10]);
});

test("the screens stay on and open unless the owner chose otherwise", () => {
  const away = t => plain(H.away(t, 60));
  assert.deepEqual(away(""), { off: 0, lock: 0 });
  assert.deepEqual(away("{ half"), { off: 0, lock: 0 });
  assert.deepEqual(away('{"menu_sound":3}'), { off: 0, lock: 0 });
  assert.deepEqual(away('{"desk":{"screens_off":5,"lock":-2}}'), { off: 300, lock: 0 });
  assert.deepEqual(away('{"desk":{"screens_off":"5","lock":10}}'), { off: 0, lock: 600 });
});
