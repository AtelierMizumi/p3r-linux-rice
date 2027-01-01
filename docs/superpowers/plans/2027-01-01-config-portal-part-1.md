# Config Portal, Part 1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [x]`) syntax for tracking.

**Goal:** Config becomes a table of lasting settings with preview, default marks and Del; nothing on it is double.

**Architecture:** `p3r-actions/src/desk.rs` holds the table (`TABLE`), the values (`Desk`) and their effects. The page in `p3r-ui`
reads only the table. The daemon runs one command, `ConfigCommand::Set(Id, i32)`.

**Tech Stack:** Rust, niri 26.04 KDL, Quickshell QML, bash.

**Spec:** `docs/superpowers/specs/2027-01-01-config-portal-design.md`

## Global Constraints

- Nothing is committed or pushed until the owner asks. The commit step of each task is left out for this reason.
- No root, no change to the owner's `niri.kdl`, live session, Wi-Fi or monitors. Tests stub every program.
- Values stay in `~/.config/p3r-desktop/settings.json`; warmth and variable refresh stay in `displays.json`.
- Enter chooses, arrows change, Del sets the default, Tab goes to the next group, no click is silent.
- Game pictures are read from the owner's own copy and never enter the repository.

## Review Focus

- `settings.json` of today, with a `desk` block and hand-made errors: old values stay, odd ones become the default.
- `niri.kdl` that sets a touchpad line inside a comment or a string: the line is not locked by it.
- niri refuses a generated file: the old file stays, the page says why, the value goes back.
- A screen is unplugged while its line is chosen: the cursor stays on a line that exists.
- The classroom picture is missing from the pack: the page opens, without it.

## Tasks

### Task 1: The table and its effects

**Files:** create `crates/p3r-actions/src/desk.rs`; modify `prefs.rs`, `displays.rs`, `lib.rs`.

**Interfaces, produced:**

```rust
pub enum Group { Desktop, Sound, Screens, Input, Away }
pub enum Id { Motion, Backdrop, MenuSound, MessageSound, VolumeStep, Warmth, WarmFrom, WarmUntil, Vrr(u8), BrightStep,
    PadSpeed, MouseSpeed, Tap, NaturalScroll, RestWhileTyping, ScrollSpeed, EdgeScroll, LeftHanded, NumLock, Layout,
    RepeatRate, RepeatDelay, ScreensOff, Lock }
pub enum Kind { Switch, Range { min: i32, max: i32, step: i32 }, Choice(&'static [i32]) }
pub struct Entry { pub id: Id, pub group: Group, pub label: &'static str, pub info: &'static str, pub kind: Kind, pub default: i32 }
pub struct Desk { .. }            // Clone, PartialEq, Debug, Default
impl Desk {
    pub fn load(settings: &Path, runner: &dyn CmdRunner) -> Desk;
    pub fn entries(&self, g: Group) -> Vec<Entry>;   // one Vrr line for each screen that can
    pub fn get(&self, id: Id) -> i32;
    pub fn locked(&self, id: Id) -> bool;            // the owner's niri.kdl sets it
    pub fn set(&mut self, id: Id, v: i32, settings: &Path, runner: &dyn CmdRunner) -> Result<(), String>;
}
impl Entry { pub fn step(&self, now: i32, by: i32) -> i32; pub fn shown(&self, v: i32) -> String; }
```

- [x] Tests: every entry has a label, a sentence and a default that `step` can reach; values survive `set` and `load`; both ends
  of every niri range pass `niri validate`; a refused file leaves the old one; commented words lock nothing.
- [x] See them fail, implement, see them pass.

### Task 2: The page

**Files:** rewrite `crates/p3r-ui/src/config.rs` and `crates/p3r-ui/tests/config.rs`; modify `policy.rs`, `pointer.rs`, `app.rs`,
`screens.rs`, `preview_offscreen.rs`.

**Interfaces:** consumes `Desk`. Produces `ConfigEvent::{Up, Down, Left, Right, Confirm, Reset, NextGroup, PrevGroup, Back,
SelectGroup, SelectRow, SetLevel}`, `ConfigCommand::Set(Id, i32)`, `ConfigState::{desk, set_desk, scroll}`.

- [x] Tests: eight lines at most, the cursor stays visible; `*` only where a value differs; Del sends the default; a locked line
  says "Set in niri.kdl" and sends nothing; the wheel scrolls; the links `audio`, `display`, `network`, `power` lead to Equip,
  Social Link and Stats.

### Task 3: Previews

**Files:** create `crates/p3r-ui/src/config_preview.rs`, `crates/p3r-daemon/src/listen.rs`.

- [x] Screens: the classroom picture multiplied by the colour of the chosen warmth.
- [x] Sound: bars after the game's equalizer, moved by `pw-record` on what the computer plays, only while the group is open.
- [x] Input: a field that shows the pointer's path, the wheel, and a letter repeating at the chosen speed.

### Task 4: Nothing twice

**Files:** `camp.rs`, `camp_art.rs`, `Sound.js`, `p3r-niri-session.sh`, `GUIDE.md`, `HUONG-DAN.md`, `keybindings.md`.

- [x] Equip loses Motion and the menu's sound, and its night line only switches. Social Link gains "More" as its last line.
- [x] The volume and brightness keys use the chosen step; the message has a volume of its own.

### Task 5: Proof

- [x] All tests, in parallel parts; pictures at 1080p, 16:10 and 4K; every line changed once in an isolated session.

## As built

- Enter on a list goes to its next value; no list opens.
- The hours of the night light are kept by the daemon's own thread, which gives wlsunset one constant warmth: wlsunset cannot
  begin a night after midnight.
- The equalizer hears the monitor of the default output through `pw-record` with `stream.capture.sink`, never the microphone,
  and only while the Sound group is open.
- The letter to hold on the Input field is E: A, S, D and W move the cursor.
- A choice that niri refuses goes back to the last one it took. A broken `niri.kdl` of the owner's is not such a refusal: niri
  says so itself, and the choice holds once that file is mended.
- What a nested session cannot show: touchpad and mouse behaviour, VRR, and the real tint of the screens.
