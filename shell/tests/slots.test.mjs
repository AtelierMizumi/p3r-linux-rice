import test from "node:test";
import assert from "node:assert/strict";
import { load } from "./load.mjs";

// Resolved against shell/p3r-shell, like every other name.
const S = load("../../sddm/p3r-reload/components/Slots.js");

test("the list scrolls only as far as the selection needs", () => {
  assert.equal(S.VISIBLE, 5);
  assert.equal(S.first(5, 0, 9), 1);
  assert.equal(S.first(8, 1, 9), 4);
  assert.equal(S.first(2, 4, 9), 2);
  assert.equal(S.first(0, 0, 3), 0);
  assert.equal(S.first(3, 2, 9), 2, "a visible selection leaves the list where it is");
});

test("a list that became shorter leaves no empty rows", () => {
  assert.equal(S.first(5, 4, 6), 1);
  assert.equal(S.first(2, 4, 3), 0);
  assert.equal(S.first(0, 0, 0), 0);
});

test("moving stops at both ends", () => {
  assert.equal(S.move(0, -1, 6), 0);
  assert.equal(S.move(5, 1, 6), 5);
  assert.equal(S.move(2, 1, 6), 3);
  assert.equal(S.move(0, 1, 0), 0);
});

test("the last session is chosen again, or the first if it is gone", () => {
  assert.equal(S.initial(-1, 6), 0);
  assert.equal(S.initial(9, 6), 0);
  assert.equal(S.initial(6, 6), 0);
  assert.equal(S.initial(3, 6), 3);
  assert.equal(S.initial(0, 0), 0);
});

test("the thumb shows the visible part of the list", () => {
  // Objects from the vm have another prototype, so copy them before a strict comparison.
  assert.deepEqual({ ...S.thumb(0, 3) }, { y: 0, h: 1 });
  assert.deepEqual({ ...S.thumb(0, 0) }, { y: 0, h: 1 });
  assert.deepEqual({ ...S.thumb(5, 10) }, { y: 0.5, h: 0.5 });
});

for (const count of [1, 5, 6, 20]) {
  test(`every one of ${count} sessions is reachable and visible, down and up`, () => {
    let selected = 0, top = 0;
    for (const by of [1, -1]) {
      const seen = new Set();
      for (let i = 0; i < count; i++) {
        top = S.first(selected, top, count);
        assert.ok(selected >= top && selected < top + S.VISIBLE, `${selected} hidden at top ${top}`);
        seen.add(selected);
        selected = S.move(selected, by, count);
      }
      assert.equal(seen.size, count);
      assert.equal(selected, by > 0 ? count - 1 : 0);
    }
  });
}
