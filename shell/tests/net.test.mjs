// Run: node --test shell/tests/
import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const N = load("Net.js"), plain = v => JSON.parse(JSON.stringify(v));
const on = { state: "on", healthy: true };
const at = (o) => N.describe({ radio: true, name: "Dorm", strength: 0.8, wired: false, internet: "full", warp: on, ...o });

test("WARP's own lines are read, broken ones are left alone", () => {
  assert.deepEqual(plain(N.warpState('{"status":"Connected","reason":"NetworkHealthy"}')), { state: "on", healthy: true });
  assert.deepEqual(plain(N.warpState('{"status":"Connecting","reason":"SettingRoutes"}')), { state: "connecting", healthy: false });
  assert.deepEqual(plain(N.warpState('{"status":"Disconnected","reason":{"SettingsChanged":{}}}')), { state: "off", healthy: false });
  assert.equal(N.warpState("Success"), null);
});

test("NetworkManager calls the net limited behind a healthy WARP: that is no trouble", () => {
  assert.equal(at({ internet: "limited" }).trouble, false);
  assert.equal(at({ internet: "limited", warp: null }).key, "no-internet");
  assert.equal(at({ internet: "limited", warp: { state: "off", healthy: false } }).line, "No internet");
});

test("no Wi-Fi, no internet and a WARP that connects are told apart", () => {
  const keys = [{}, { name: "" }, { internet: "portal", warp: null }, { warp: { state: "connecting", healthy: false } }, { name: "", radio: false }].map(o => at(o));
  assert.deepEqual(keys.map(d => d.key), ["ok", "none", "portal", "warp", "radio-off"]);
  assert.deepEqual(keys.map(d => d.trouble), [false, true, true, true, false], "a radio turned off by hand is no trouble");
  assert.equal(new Set(keys.map(d => d.name + d.line)).size, 5);
});

test("a sign-in page is told even while WARP tries to connect through it", () => {
  assert.equal(at({ internet: "portal", warp: { state: "connecting", healthy: false } }).key, "portal");
});

test("a cable counts as a network, a machine without WARP does not speak of it", () => {
  assert.deepEqual([at({ name: "", wired: true }).name, at({ name: "", wired: true }).trouble], ["Cable", false]);
  assert.equal(at({ warp: null }).line, "");
  assert.equal(at({ warp: { state: "off", healthy: false } }).line, "WARP off");
});

test("the signal is one to four bars, none without Wi-Fi", () => {
  assert.deepEqual([0.02, 0.3, 0.55, 0.8, 1].map(s => at({ strength: s }).bars), [1, 2, 3, 4, 4]);
  assert.equal(at({ name: "" }).bars, 0);
});
