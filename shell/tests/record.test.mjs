// Run: node --test shell/tests/
import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const R = load("Record.js"), read = line => JSON.parse(JSON.stringify(R.read(line)));

test("the length of a recording reads like a clock", () => {
  assert.deepEqual([0, 9, 75, 3725, -3].map(R.length), ["0:00", "0:09", "1:15", "1:02:05", "0:00"]);
});

test("starting and stopping change the plate and say nothing", () => {
  assert.deepEqual(read("record on 1735600000"), { since: 1735600000, stopping: false });
  assert.deepEqual(read("record stopping"), { stopping: true });
});

test("a finished recording is offered with its path, spaces and all", () => {
  const n = read("record saved 75 sound /home/a/My Videos/P3R-1.mkv");
  assert.deepEqual(n, { since: 0, stopping: false, title: "The recording is saved", body: "1:15. Click to watch it.", file: "/home/a/My Videos/P3R-1.mkv" });
  assert.match(read("record saved 75 silent /a.mkv").body, /no sound/);
  const cut = read("record cut 5 sound /a.mkv");
  assert.match(cut.title, /ended by itself/);
  assert.equal(cut.file, "/a.mkv");
});

test("a recording that does not start says why", () => {
  assert.match(read("record failed missing").body, /wf-recorder/);
  assert.match(read("record failed full").body, /room/);
  assert.equal(read("record failed start").since, 0);
  assert.equal(R.read("record nonsense"), null);
});
