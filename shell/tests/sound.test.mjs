import test from "node:test";
import assert from "node:assert";
import { load } from "./load.mjs";
const S = load("Sound.js");

test("messages are as loud as the menu is set", () => {
  const at = p => S.chimeVolume(JSON.stringify({ menu_sound: p }), false);
  assert.equal(at(0), 0);
  assert.ok(at(10) < at(50) && at(50) < at(100) && at(100) <= 1);
  assert.ok(Math.abs(at(50) - 0.097) < 1e-6);
  assert.ok(S.chimeVolume("{}", true) < S.chimeVolume("{}", false), "the game's own file is hotter");
});

test("messages can have a loudness of their own", () => {
  const at = o => S.chimeVolume(JSON.stringify(o), false);
  assert.equal(at({ menu_sound: 80, message_sound: 20 }), at({ menu_sound: 20 }));
  assert.equal(at({ menu_sound: 80, message_sound: 0 }), 0);
  assert.equal(at({ menu_sound: 80 }), at({ menu_sound: 80, message_sound: "loud" }), "else they follow the menu");
});

test("without a readable setting the default holds", () => {
  for (const bad of ["", "broken", "{}", '{"menu_sound":"loud"}', '{"menu_sound":-3}', "null"])
    assert.equal(S.chimeVolume(bad, false), S.chimeVolume('{"menu_sound":40}', false), bad);
});
