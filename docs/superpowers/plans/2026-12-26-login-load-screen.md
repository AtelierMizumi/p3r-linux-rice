# Login as the Load screen: implementation plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** the SDDM greeter looks like the game's Load screen, with sessions as save slots.

**Architecture:** `Main.qml` keeps users, login and power. A new `LoadScreen.qml` draws the slots, `Slots.js` decides what is
visible, and a build script prepares the art that the installer copies into the theme folder.

**Tech Stack:** SDDM QML theme (Qt 6), Node test runner, Python 3 + numpy + Pillow, bash.

**Spec:** `../specs/2026-12-26-title-lock-and-login-design.md`. **Picture to match:** `2026-12/login-sketch/still.jpg` and `login.mp4` in the artifacts.

## Global Constraints
- The constraints of `2026-12-26-title-lock-and-day-change.md` apply: no game files in git, never NVIDIA, no real wrong passwords, commits only as allowed.
- Do Task 0 of that plan first. Otherwise the two plans are independent.
- The greeter must log in with no art, no fonts and no session list. It never reads the owner's home.
- `sudo` and the real installation are the owner's.
- Measures are for 1920x1080; other sizes scale by height and stay anchored left.

## Review Focus
- More sessions than fit: the last is reachable and visible (Task 1).
- The last session was uninstalled: the first is chosen, and login works (Task 1).
- Wrong password: the chosen session stays and the field empties and keeps focus (Task 3).
- Vietnamese name, or a session name too long for the slot: no missing letters, no overlap (Task 3).
- Theme folder without art: the present look, and login works (Task 3).

---

### Task 0: Approval (GATE)
- [ ] The owner approves `login-sketch/login.mp4` or names changes. Changes go into the sketch first. **Stop until then.**

### Task 1: `Slots.js`
**Files:** Create `sddm/p3r-reload/components/Slots.js`, `shell/tests/slots.test.mjs`. Modify `shell/tests/load.mjs` to accept `../../sddm/p3r-reload/components/Slots.js` (it resolves names against `shell/p3r-shell`)

**Produces:** `VISIBLE = 5` (a sixth slot is cut off, as in the sketch); `first(selected, top, count) -> top`; `move(selected, by, count) -> selected`, stopping at the ends; `initial(last, count) -> index`; `thumb(top, count) -> {y, h}` as fractions of the bar.

- [ ] Failing tests: `first(5,0,9) === 1`; `first(8,1,9) === 4`; `first(2,4,9) === 2`; `first(0,0,3) === 0`; `move(0,-1,6) === 0`; `move(5,1,6) === 5`; `move(0,1,0) === 0`; `initial(-1,6) === 0`; `initial(9,6) === 0`; `initial(3,6) === 3`; `thumb(0,3)` equals `{y:0,h:1}`; `thumb(5,10)` equals `{y:.5,h:.5}`. Walking `move` down through 1, 5, 6 and 20 sessions keeps the selection inside `[top, top + VISIBLE)` at every step.
- [ ] Run `node --test shell/tests/slots.test.mjs`, see it fail, implement, pass. Commit: `feat(sddm): keep every session reachable in the slot list`

### Task 2: Art for the theme
**Files:** Create `scripts/build-login.py`, `scripts/test_build_login.py`. Modify `scripts/install-session.sh`, `scripts/test_m6_scripts.sh`

**Interfaces:** `build-login.py [--store DIR] [--wallpaper FILE] [--out DIR]` writes `background.png` (formula of `login-sketch/bg.py`), `atlas0.png`, `atlas2.png`, `word.json` (the `LOAD` and `LOAD_Line` shapes) and `Amrys-Medium.otf` to `~/.local/share/p3r-desktop/login`. The installer option `--login-art DIR` defaults to that folder of the user who called `sudo`, and copies those five files to `<theme>/art/`.

- [ ] Failing unit test: `grade(image) -> image` on the sketch's wallpaper equals `login-sketch/bg.png` within 2 of 255 per channel. A flat grey input keeps its size and darkens downwards.
- [ ] Failing installer tests: five files copied with mode 0644; without the folder the install succeeds and `art/` is absent; the uninstaller removes `art/`; `--dry-run` writes nothing.
- [ ] Implement, run both suites, commit: `feat(sddm): prepare and install the Load screen's art`

### Task 3: The screen
**Files:** Create `sddm/p3r-reload/components/LoadScreen.qml`. Modify `Main.qml`, `theme.conf`, `scripts/preview-sddm.sh`, `docs/install-session.md`

**Interfaces:** `LoadScreen` has `required property var sessions` (`[{name}]`), `property int selected`, `required property string userName`, `property string message`, `property bool error`, `property bool busy`; `readonly property bool ready` (all five files loaded); signals `login(string password)` and `powerRequested()`.

- [ ] Port `screen(t, st)` of the sketch: same positions, colours and times (slot pitch 129.7, height 120, chosen slot 1400x170 at 138,165). Names in Be Vietnam Pro where Amrys lacks a letter; long names end in "…" before the clock.
- [ ] Keys: Up and Down choose the session, Enter logs in, F10 opens the present `PowerBar`. If there are several users, F2 changes the user (ours). The mouse works on slots too. Letters always go to the password.
- [ ] `Main.qml` shows `LoadScreen` when `ready`, otherwise the present layout. Login, failure and power stay in `Main.qml`.
- [ ] Extend `preview-sddm.sh` with `--sessions N` and `--no-art`, using the greeter's test mode, off-screen. Take pictures of: start, 12 sessions with the last chosen, error, a 60-letter session name, no art.
- [ ] Compare start and error with the sketch at full size, and look at the other three.
- [ ] Run all suites. Commit: `feat(sddm): log in through the game's Load screen`

### Task 4: Hand over
- [ ] Send the pictures and the install command without `--no-sddm-theme`. Before the owner logs out, say how to return: `scripts/uninstall-session.sh`, or from a TTY remove `20-p3r-sddm.conf` from the SDDM configuration folder.
- [ ] Say that the real greeter was not tried until the owner has logged in once.
