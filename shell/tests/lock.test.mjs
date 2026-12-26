import test from "node:test";
import assert from "node:assert";
import { load } from "./load.mjs";
const L = load("Lock.js");
const run = (...ev) => ev.reduce((s, e) => L.step(s, typeof e === "string" ? { type: e } : e), L.start());
const typed = t => ({ type: "text", text: t });

test("the picture follows the hour", () => {
  const at = h => L.scene(new Date(2026, 11, 27, h));
  assert.deepEqual([0, 5, 6, 16, 17, 23].map(at), ["night", "night", "day", "day", "night", "night"]);
});
test("the first letter opens the field and stays in it", () => {
  const s = run(typed("a"));
  assert.strictEqual(s.phase, "entry"); assert.strictEqual(s.text, "a");
});
test("opening without a letter leaves the field empty", () => assert.strictEqual(run("open").text, ""));
test("enter on an empty field asks for the password and checks nothing", () => {
  const s = run("open", "submit");
  assert.strictEqual(s.phase, "entry"); assert.strictEqual(s.message, "Enter your password.");
});
test("one attempt at a time, nothing carried over", () => {
  const s = run(typed("ab"), "submit");
  assert.strictEqual(s.phase, "checking"); assert.strictEqual(s.text, "");
  assert.deepEqual(L.step(s, { type: "submit" }), s);
  assert.deepEqual(L.step(s, typed("x")), s);
  assert.deepEqual(L.step(s, { type: "escape" }), s);
});
test("PAM's own message wins", () => {
  const f = pam => run(typed("ab"), "submit", { type: "fail", pam });
  assert.strictEqual(f("").message, "Wrong password. Try again.");
  assert.strictEqual(f("The account is locked").message, "The account is locked");
  assert.strictEqual(f("").phase, "entry"); assert.strictEqual(f("").error, true);
});
test("typing clears the error; escape and rest go back to the title", () => {
  const bad = run(typed("ab"), "submit", { type: "fail", pam: "" });
  assert.strictEqual(L.step(bad, typed("c")).error, false);
  for (const e of ["escape", "idle"]) assert.deepEqual(L.step(bad, { type: e }), L.start());
});
test("success returns to the start", () => assert.deepEqual(run(typed("ab"), "submit", "ok"), L.start()));
test("emptying the field keeps it open, and clearing it by hand is no attempt", () => {
  const s = run(typed("a"), typed(""));
  assert.strictEqual(s.phase, "entry"); assert.strictEqual(s.text, "");
  assert.deepEqual(run(typed("")), L.start());
});
test("a state is never changed in place", () => {
  const s = run(typed("a")), was = JSON.stringify(s);
  L.step(s, typed("ab")); L.step(s, { type: "submit" });
  assert.strictEqual(JSON.stringify(s), was);
});
