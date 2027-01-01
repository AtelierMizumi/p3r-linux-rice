// Run: node --test shell/tests/
import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";
const N = load("Niri.js"), plain = v => JSON.parse(JSON.stringify(v));
const win = (id, ws, o = {}) => ({ id, title: "w" + id, workspace_id: ws, is_focused: false, is_urgent: false, layout: { pos_in_scrolling_layout: [id, 1], tile_size: [10, 10] }, ...o });
const ws = (id, output, o = {}) => ({ id, output, is_active: false, is_focused: false, is_urgent: false, active_window_id: null, ...o });
const start = () => [
  { WorkspacesChanged: { workspaces: [ws(1, "A", { is_active: true, is_focused: true, active_window_id: 1 }), ws(2, "A"), ws(3, "B", { is_active: true })] } },
  { WindowsChanged: { windows: [win(1, 1, { is_focused: true }), win(2, 1), win(3, 3)] } },
].reduce(N.step, N.empty());
const after = (...ev) => plain(ev.reduce(N.step, start()));
const on = (list, key) => list.filter(x => x[key]).map(x => x.id);

test("focus is in one place only", () => {
  assert.deepEqual(on(after({ WindowFocusChanged: { id: 2 } }).windows, "is_focused"), [2]);
  assert.deepEqual(on(after({ WindowFocusChanged: { id: null } }).windows, "is_focused"), []);
  assert.deepEqual(on(after({ WindowOpenedOrChanged: { window: win(9, 1, { is_focused: true }) } }).windows, "is_focused"), [9]);
});

test("a workspace shown on one screen leaves the other screen alone", () => {
  const s = after({ WorkspaceActivated: { id: 2, focused: true } });
  assert.deepEqual([on(s.workspaces, "is_active"), on(s.workspaces, "is_focused")], [[2, 3], [2]]);
  const t = after({ WorkspaceActivated: { id: 2, focused: false } });
  assert.deepEqual([on(t.workspaces, "is_active"), on(t.workspaces, "is_focused")], [[2, 3], [1]]);
});

test("windows come, change and go", () => {
  assert.deepEqual(after({ WindowOpenedOrChanged: { window: win(2, 3, { title: "new" }) } }).windows.map(w => [w.id, w.title, w.workspace_id]), [[1, "w1", 1], [2, "new", 3], [3, "w3", 3]]);
  assert.deepEqual(after({ WindowClosed: { id: 2 } }).windows.map(w => w.id), [1, 3]);
  assert.equal(after({ WorkspaceActiveWindowChanged: { workspace_id: 1, active_window_id: 2 } }).workspaces[0].active_window_id, 2);
  assert.deepEqual(on(after({ WindowUrgencyChanged: { id: 3, urgent: true } }).windows, "is_urgent"), [3]);
  assert.deepEqual(on(after({ WorkspaceUrgencyChanged: { id: 3, urgent: true } }).workspaces, "is_urgent"), [3]);
});

test("a moved window is news, one that only grows is not", () => {
  const s = start();
  assert.equal(N.step(s, { WindowLayoutsChanged: { changes: [[1, { pos_in_scrolling_layout: [1, 1], tile_size: [99, 10] }]] } }), s);
  assert.deepEqual(after({ WindowLayoutsChanged: { changes: [[1, { pos_in_scrolling_layout: [4, 1], tile_size: [10, 10] }]] } }).windows[0].layout.pos_in_scrolling_layout, [4, 1]);
});

test("what says nothing new changes nothing, so nothing is drawn again", () => {
  const s = start();
  for (const e of [{ OverviewOpenedOrClosed: { is_open: true } }, { WindowClosed: { id: 77 } }, { WindowFocusChanged: { id: 1 } }, { SomethingNew: {} }])
    assert.equal(N.step(s, e), s, JSON.stringify(e));
});
