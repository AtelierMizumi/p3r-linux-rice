# Title-screen lock and day change: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** locking shows the game's title screen, and the first unlock of a new day plays the game's day change.

**Architecture:** Blender turns the extracted title level into picture layers, once. `LockScreen.qml` keeps PAM, the mark file and
`secure`; a new `TitleScene.qml` only draws, and `Lock.js` / `DayChange.js` hold the decisions, tested with Node. The day
change is a separate Quickshell process, like `MidnightScene.qml`.

**Tech Stack:** Quickshell (QML, PAM, WlSessionLock), Qt shaders, Node test runner, Python 3 + numpy + Pillow, Blender 5.3.

**Spec:** `../specs/2026-12-26-title-lock-and-login-design.md`

## Global Constraints
- `ACCESS-POLICY.md` applies. Game files and anything made from them go to `~/.local/share/p3r-desktop` or the artifacts folder, never to git.
- **Never send a wrong password to `system-auth` in a test:** `pam_faillock` would lock the owner's account. No variable in the
  shipped shell may replace PAM. Tests copy the shell folder and change the copy.
- Rendering and nested tests: CPU or Intel, never NVIDIA, no sound. Screens are opened with `scripts/off-screen.sh`. Never lock the owner's real session.
- No frame while nothing changes. Both owner screens are 1920x1080, scale 1.
- Text on screen: titles in the game's look, sentences in Be Vietnam Pro.
- One session writes to this repository at a time. Commit only as the owner allowed; no push.

## Review Focus
- Typing the password at once, without looking: no letter may be lost (Task 4).
- Layers missing, cut short or not yet loaded: the lock covers the screen and unlocks (Task 5).
- Account locked by faillock: PAM's message is shown, not "wrong password" (Task 4).
- Enter twice, or a key during checking: one PAM attempt, and no letters carried into the next try (Task 4).
- Two screens, one unplugged while locked: the other still takes the password (Task 5).

## Files
| File | Job |
|---|---|
| `data/asset-sets/title.txt` | adds the missing skeleton |
| `scripts/build-title.py`, `scripts/title_scene.py` | checks and packs the layers; the Blender side |
| `shell/p3r-shell/Lock.js`, `DayChange.js` | decisions |
| `shell/p3r-shell/TitleScene.qml`, `LockScreen.qml` | drawing; lock and PAM |
| `shell/p3r-shell/DayChange.qml`, `DayChangeScene.qml` | starts the scene; the scene |
| `scripts/build-day-change.py` | shapes and curves of the day change |

---

### Task 0: Clean start
- [ ] Ask the owner to allow committing the finished window, terminal and extractor work. This plan edits the same `install-session.sh`, `p3r-niri-session.sh` and `test_m6_scripts.sh`.
- [ ] Run `bash scripts/test_m6_scripts.sh`, `python3 -m unittest scripts/test_window_look.py` and `dotnet test tools/p3r-extract/tests/P3rExtract.Tests`; all pass. Commit in two parts: extractor, windows and terminal. `git status --short` is then empty apart from these documents.

### Task 1: Makoto's pose
The ten title animations failed to convert ("Failed to load skeleton"). Makoto's names `SK_PC0001_BaseSkelton`, which is in the
game index but not in the store: `Models/*Title*` cannot match it. Only the night picture needs it; Task 2 can start with the day.

**Files:** Modify `data/asset-sets/title.txt`

- [ ] Add the line `P3R/Content/Xrd777/Characters/Player/PC0001/Models/SK_PC0001_BaseSkelton.uasset`.
- [ ] The **owner** runs `scripts/grab-assets.sh title` (needs the key; finished files are kept).
- [ ] Run `dotnet tools/p3r-extract/bin/Release/net10.0/p3r-extract.dll convert --store <store> --match '**/A_PC0001_UIA0031_BASE_Title*' --kinds anim --force`. Expected: 1 converted, 0 failed, 101 frames.
- [ ] If it still fails, stop and report: the skeleton was not the only cause. Do not pose Makoto by hand.
- [ ] Commit: `feat(extract): grab the title pose's skeleton`

### Task 2: The two pictures, compared with the game
**Files:** Create `scripts/title_scene.py`; stills in the artifacts, `2026-12/title-refs/`; renders in `2026-12/title-sketch/`

**Produces:** `blender -b -P scripts/title_scene.py -- --store DIR --scene night|day --out DIR [--fit FILE]`, writing
`{sky,clouds,room,makoto}.png` for night and `{sky,room,blossom}.png` for day: 1920x1080 RGBA, straight alpha, all with one camera.

- [ ] Save reference stills from YouTube through the built-in browser (video drawn to a canvas): night `dCDpx0a0ACc` at 425 s, day `zZ1GoHSWpxs`. Take three moments of each to see what moves.
- [ ] Place every mesh of `LV_Title_BG` plus `LV_Title_Before` or `LV_Title_After` from the level JSON (Unreal is centimetres, Z up, left-handed: mirror Y). Cycles on the CPU.
- [ ] Start from the level's camera: location (268.729, 152.370, 83.853), yaw -195.00014, pitch 0, field of view 90 (the level stores none, so this is the engine default). The game may move it in code: fit location, yaw and field of view to at least 8 marked points of the still (window corners, desk edges, moon). Accept at a mean error of 6 px or less at 1920x1080. Keep the result in `title-sketch/fit.json`.
- [ ] Dress only what the camera sees, from the `MI_Title_*` files. Read the shader of `MI_EN_P_TitleFil` (the level's post-process) before touching the cyan grade; the notes name the unpacking tool.
- [ ] Night only: Makoto from `SK_PC0001_Title_00`, frame 0 of the Task 1 animation, placed by the still. Lines only from the model's own `OlOp` hull.
- [ ] Put still and render side by side at full size and look: room edges, moon, colours, Makoto's face. Correct until only small differences remain, and list those.

### Task 3: Moving sketch and approval (GATE)
**Files:** artifacts only: `title-sketch/index.html`, `title-sketch/title.json`, `title-sketch/lock.mp4`

**Produces:** `title.json`, read later by the QML. All positions in a 1920x1080 frame:
`{"version":1,"scenes":{"night":{"layers":["sky","clouds","room","makoto"]},"day":{"layers":["sky","room","blossom"]}},"prompt":{"x","y","size","color","pulseMs"},"field":{"x","y","w","h"},"clock":{"x","y","size"},"drift":{"layer","pxPerSecond"},"openMs"}`, with a number or colour for every key.

- [ ] Take prompt place, colour and pulse from the stills. Field and clock are ours: quiet, in the prompt's own lettering, no panel.
- [ ] Film, 15 s: lock at night, prompt, typing, wrong password, right password, then the day picture. Reuse `ren.mjs` and `shot.mjs` of `day-sketch`.
- [ ] Send the film and one still per scene to the owner. **Stop until they approve.** Changes go into `title.json` first.

### Task 4: `Lock.js`
**Files:** Create `shell/p3r-shell/Lock.js`, `shell/tests/lock.test.mjs`

**Produces:**
- `scene(date) -> "day" | "night"`
- `start() -> {phase:"title", text:"", message:"", error:false}`
- `step(state, event) -> state`, never changing its argument; phases `title`, `entry`, `checking`. Events: `{type:"text",text}` (the whole new field content), `open`, `submit`, `escape`, `idle`, `ok`, `{type:"fail",pam}`.

- [ ] Write the failing tests:

```js
import test from "node:test";
import assert from "node:assert/strict";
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
  assert.equal(s.phase, "entry"); assert.equal(s.text, "a");
});
test("opening without a letter leaves the field empty", () => assert.equal(run("open").text, ""));
test("enter on an empty field asks for the password and checks nothing", () => {
  const s = run("open", "submit");
  assert.equal(s.phase, "entry"); assert.equal(s.message, "Enter your password.");
});
test("one attempt at a time, nothing carried over", () => {
  const s = run(typed("ab"), "submit");
  assert.equal(s.phase, "checking"); assert.equal(s.text, "");
  assert.deepEqual(L.step(s, { type: "submit" }), s);
  assert.deepEqual(L.step(s, typed("x")), s);
  assert.deepEqual(L.step(s, { type: "escape" }), s);
});
test("PAM's own message wins", () => {
  const f = pam => run(typed("ab"), "submit", { type: "fail", pam });
  assert.equal(f("").message, "Wrong password. Try again.");
  assert.equal(f("The account is locked").message, "The account is locked");
  assert.equal(f("").phase, "entry"); assert.equal(f("").error, true);
});
test("typing clears the error; escape and rest go back to the title", () => {
  const bad = run(typed("ab"), "submit", { type: "fail", pam: "" });
  assert.equal(L.step(bad, typed("c")).error, false);
  for (const e of ["escape", "idle"]) assert.deepEqual(L.step(bad, { type: e }), L.start());
});
test("success returns to the start", () => assert.deepEqual(run(typed("ab"), "submit", "ok"), L.start()));
```

- [ ] Run `node --test shell/tests/lock.test.mjs`: fails, `Lock.js` missing.
- [ ] Implement as a `.pragma library`. `load.mjs` gives only `Date` and `Math`, so `scene` compares hours itself (6 to 16 is day).
- [ ] Run `node --test shell/tests/`: all pass. Commit: `feat(shell): decide the lock screen's states in Lock.js`

### Task 5: The lock on screen
**Files:** Create `scripts/build-title.py`, `scripts/test_build_title.py`, `shell/p3r-shell/TitleScene.qml`, `scripts/test-lock.sh`. Modify `shell/p3r-shell/LockScreen.qml`, `scripts/p3r-niri-session.sh`, `scripts/test_m6_scripts.sh`, `docs/extracting-assets.md`

**Interfaces:**
- `build-title.py [--store DIR] [--fit FILE] [--layout FILE] [--out DIR]` runs Blender for both scenes and writes `title.json` and `<scene>-<layer>.png` to `~/.local/share/p3r-desktop/title`. It writes to a temporary folder and swaps at the end. Function under test: `check(folder: Path) -> list[str]`, the problems found (empty = good).
- The session wrapper exports `P3R_TITLE_DIR` when `title.json` exists, like `P3R_HUD_DIR`.
- `TitleScene.qml`: `required property string dir`, `required property string scene`, `required property var state` (Task 4), `required property date now`, `required property bool mayMove`; `readonly property bool pictured`; signal `opened()`. No PAM and no keyboard in it.

- [ ] Commit the approved `fit.json` and `title.json` as `data/title-fit.json` and `data/title-layout.json`: they are our measurements, not game files.
- [ ] Write failing tests for `check`: a good folder gives `[]`; one problem each for a missing layer, a layer of another size, an unreadable PNG and a missing `prompt.x`. Then implement and run `python3 -m unittest scripts/test_build_title.py`.
- [ ] Add to `test_m6_scripts.sh`: the wrapper sets `P3R_TITLE_DIR` only if `title.json` exists. See it fail, then implement.
- [ ] Write `scripts/test-lock.sh`, run as `scripts/off-screen.sh -- scripts/test-lock.sh OUT`. It copies `shell/p3r-shell` to a temporary folder and points **the copy's** `PamContext` at a temporary `configDirectory` whose service is `pam_permit.so`, then `pam_deny.so`. It starts the copy in a nested niri with its own runtime directory, locks through the shell's IPC socket, types with the `keys` example and takes pictures. It must refuse to run if the copy still says `system-auth`. Checks:
  1. `secure` within 1 s with layers, with an empty `P3R_TITLE_DIR` and with a truncated PNG
  2. typing at once then Enter unlocks (permit)
  3. deny shows the message and stays locked
  4. killing and restarting the shell while locked shows the lock again
  5. with two outputs, removing the focused one leaves a working field on the other
  6. no new frame between 12 s and 20 s after the last key
- [ ] Run it against the present lock screen: 1 to 4 pass (the safety net), 6 is recorded.
- [ ] Rewrite only the drawing in `LockScreen.qml`: `TitleScene` over `#050a26`, `Image.asynchronous: true`, one invisible `TextInput` per surface that always has focus and feeds `step`. Keep PAM, `mark`, `lockNow` and `secure` as they are, except: collect `pam.message` when `messageIsError` and pass it to `fail`, and clear it at each `pam.start()`. Remove the red slash, "LOCKED" and "ACCESS TERMINAL".
- [ ] Run `test-lock.sh` again: all six pass. Compare its pictures with the approved sketch at full size.
- [ ] Run every shell, script and unittest suite. Commit: `feat(shell): lock with the game's title screen`

### Task 6: When the day changes
**Files:** Create `shell/p3r-shell/DayChange.js`, `shell/tests/daychange.test.mjs`

**Produces:** `key(date) -> "YYYY-MM-DD"` (local time) and `decide({shown, now, darkHour, workspaces, windows}) -> {play, mark}`, with workspaces and windows shaped as in `Midnight.mayPlay` and `darkHour` true while it is the Dark Hour now.

- [ ] Write the failing tests as one table, with `now` = 2026-12-27 07:30 unless given:

| Case | play | mark |
|---|---|---|
| `shown` 2026-12-26, empty desktop | true | true |
| `shown` 2026-12-27 | false | false |
| `shown` "" or "garbage" | false | true |
| `shown` 2026-12-28 (clock went back) | false | true |
| window on a visible workspace | false | true |
| window on a hidden workspace | true | true |
| `darkHour`, 00:20, `shown` 2026-12-26 | false | false |
| `shown` 2026-12-20 (a week away) | true | true |

  Also `key(new Date(2026, 0, 5, 0, 1)) === "2026-01-05"`.
- [ ] Run, see it fail, implement, run `node --test shell/tests/`. Commit: `feat(shell): decide when the day change plays`

### Task 7: The day-change scene
**Files:** Create `scripts/build-day-change.py`, `scripts/test_build_day_change.py`, `shell/p3r-shell/DayChange.qml`, `shell/p3r-shell/DayChangeScene.qml`. Modify `shell.qml`, `scripts/p3r-niri-session.sh`, `scripts/test_m6_scripts.sh`

**Interfaces:**
- Consumes `DayChange.decide` and `lockScreen.locked` turning false.
- `build-day-change.py [--store DIR] [--out DIR]` writes `day.json` (the `S` shapes and `C` curves of the sketch's `data.json`) and `atlas.png` to `~/.local/share/p3r-desktop/day-change`. The wrapper exports `P3R_DAY_DIR`.
- `DayChangeScene.qml` reads `P3R_DAY_DIR` and `P3R_DAY_DATE` (`YYYY-MM-DD`, the new date). `p3r-niri-session --day-change` plays it at any time without marking the date.

- [ ] Write a failing test that the script's output from the store equals the approved `data.json`, number for number to 1e-4; skip it only if the store is absent. Implement.
- [ ] Port the sketch's `scene(t)` with the same times (`T`: open .47, move 1.80, rip 2.17, limit 2.15, out 3.40, wipe 4.12, end 4.67). Use a `Canvas` with the threaded render strategy; if the nested run gives under 55 frames/s, change to `Shape` items before anything else.
- [ ] The first frame must cover the desktop before the lock leaves: start the process when PAM succeeds and release the lock at its "ready" line, **or after 300 ms at the latest**. A scene that fails must never keep the session locked; test with a scene that exits at once and one that hangs.
- [ ] Any key or click ends it; a hard limit of 8 s ends it regardless.
- [ ] Render t = 0.3, 1.0, 2.0, 2.4, 3.6, 4.3 in a nested session and compare with the sketch at the same times.
- [ ] Run all suites. Commit: `feat(shell): play the game's day change at the first unlock of a day`

### Task 8: Hand over
- [ ] Update `docs/install-session.md`, `docs/extracting-assets.md` and the "Day change" line of the look-and-motion spec.
- [ ] Film lock, unlock and day change in the nested session, with the stand-ins of `full-demo/tools/bin`, and send it.
- [ ] Give the owner the install command, `scripts/install-session.sh --no-sddm-theme --with-safe-mode`, and say plainly what was never tried: real password, real sleep, two real screens.
