import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const N = load("Notes.js");
const note = (id, o = {}) => ({ id, app: "Messenger", title: "Minh", body: "Hi", urgent: false, ...o });
const plainJson = x => JSON.parse(JSON.stringify(x));

test("a sender cannot smuggle markup in", () => {
  assert.equal(N.plain("<b>Hi</b> &lt;you&gt; &amp; me<br>two"), "Hi <you> & me two");
  assert.equal(N.plain('<img src="http://x/y.png">seen'), "seen");
  assert.equal(N.plain("a < b and 3 > 2"), "a < b and 3 > 2");
  assert.equal(N.plain("  many \n\n lines\t"), "many lines");
  assert.equal(N.plain(undefined), "");
});

test("one call-out at a time, in order, urgent first", () => {
  let s = N.empty();
  s = N.accept(s, note(1), false);
  assert.equal(s.current.id, 1);
  s = N.accept(s, note(2), false);
  s = N.accept(s, note(3, { urgent: true }), false);
  assert.equal(s.current.id, 1, "what is being read stays");
  s = N.fold(s);
  assert.equal(s.current.id, 3);
  s = N.fold(s);
  assert.equal(s.current.id, 2);
  s = N.fold(s);
  assert.equal(s.current, null);
  assert.equal(s.unread, 3);
  assert.deepEqual(plainJson(s.log.map(n => n.id)), [3, 2, 1], "newest first");
});

test("quiet only counts, urgent still speaks", () => {
  let s = N.accept(N.empty(), note(1), true);
  assert.equal(s.current, null);
  assert.equal(s.unread, 1);
  s = N.accept(s, note(2, { urgent: true }), true);
  assert.equal(s.current.id, 2);
});

test("the same id is an update, not a second message", () => {
  let s = N.accept(N.empty(), note(1), false);
  s = N.accept(s, note(1, { body: "50 %" }), false);
  assert.equal(s.current.body, "50 %");
  assert.equal(s.log.length, 1);
  assert.equal(s.unread, 1);
});

test("a flood does not replay for minutes", () => {
  let s = N.empty();
  for (let i = 1; i <= 50; i++) s = N.accept(s, note(i), false);
  assert.ok(s.queue.length <= 3, String(s.queue.length));
  assert.equal(s.queue.at(-1).id, 50, "the newest is kept");
  assert.equal(s.unread, 50);
});

test("closing removes it everywhere and reading clears the count", () => {
  let s = N.empty();
  for (const i of [1, 2, 3]) s = N.accept(s, note(i), false);
  s = N.remove(s, 2);
  assert.deepEqual(plainJson(s.log.map(n => n.id)), [3, 1]);
  assert.equal(s.unread, 2);
  s = N.remove(s, 1);
  assert.equal(s.current.id, 3, "the next one follows");
  s = N.read(s);
  assert.equal(s.unread, 0);
  assert.equal(s.log.length, 1);
});

test("the log is bounded", () => {
  let s = N.empty();
  for (let i = 1; i <= 300; i++) s = N.accept(s, note(i), true);
  assert.equal(s.log.length, 60);
  assert.equal(N.countLabel(120), "99+");
  assert.equal(N.countLabel(7), "7");
});

test("pictures come from this computer only", () => {
  for (const ok of ["image://qsimage/1/2", "file:///tmp/a.png"]) assert.equal(N.localPicture(ok), ok);
  assert.equal(N.localPicture("/usr/share/a b.png"), "file:///usr/share/a%20b.png");
  for (const bad of ["http://x/y.png", "https://x/y.png", "//x/y.png", "file://host/y.png", "firefox", "", undefined, "qrc:/x"])
    assert.equal(N.localPicture(bad), "", String(bad));
});

test("a face sent along is told from the sign of a program", () => {
  for (const face of ["image://qsimage/1/2", "file:///home/me/.cache/chat/avatar.png", "/tmp/face.jpg"]) assert.equal(N.isPhoto(face), true, face);
  for (const sign of ["", undefined, "firefox", "image://icon/firefox", "/usr/share/icons/hicolor/48x48/apps/firefox.png", "file:///usr/share/pixmaps/x.png", "/opt/app/icon.svg", "http://x/y.png"])
    assert.equal(N.isPhoto(sign), false, String(sign));
});

test("an update that turns urgent speaks, even when quiet or already folded", () => {
  let s = N.fold(N.accept(N.empty(), note(1), false));
  s = N.accept(s, note(1, { body: "5 %", urgent: true }), true);
  assert.equal(s.current.body, "5 %");
  assert.equal(s.log.length, 1);
  assert.equal(s.unread, 1);
});

test("new words in a message already read are counted again, without speaking", () => {
  let s = N.accept(N.accept(N.empty(), note(1), false), note(2), false);
  s = N.read(s);
  s = N.accept(s, note(1, { body: "Two new messages" }), false);
  assert.equal(s.current, null);
  assert.equal(s.unread, 1);
  assert.deepEqual(plainJson(s.log.map(n => n.id)), [1, 2]);
  s = N.accept(s, note(1, { body: "Two new messages", icon: "x" }), false);
  assert.equal(s.unread, 1, "a new picture is not news");
});

test("a flood never pushes out an urgent message or the one on screen", () => {
  let s = N.accept(N.empty(), note(1, { urgent: true }), true);
  for (let i = 2; i <= 200; i++) s = N.accept(s, note(i), true);
  assert.equal(s.current.id, 1);
  assert.ok(s.log.some(n => n.id === 1));
  assert.equal(s.log.length, 60);
  s = N.empty();
  for (let i = 1; i <= 6; i++) s = N.accept(s, note(i, { urgent: true }), true);
  const spoken = [];
  while (s.current) { spoken.push(s.current.id); s = N.fold(s); }
  assert.deepEqual(spoken, [1, 2, 3, 4, 5, 6]);
  for (let i = 1; i <= 500; i++) s = N.accept(s, note(i + 100, { urgent: true }), true);
  assert.ok(s.queue.length <= 10 && s.log.length <= 60, "even urgent ones are bounded");
});
