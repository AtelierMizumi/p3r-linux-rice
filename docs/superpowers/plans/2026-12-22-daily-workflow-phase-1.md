# Daily Workflow Phase 1 (Direct) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use subagent-driven-development (recommended) or executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Every daily job costs one key plus typing: direct keys, `Esc` back to work, search that finds everything, and a way to shut down.

**Architecture:** The daemon already has deep links (`toggle <screen>`), so keys only need the session wrapper to pass a screen name. The `Controller` learns whether a screen was opened directly and what was typed on Root. Search stays in `SkillState`; windows and desktop pages join it as extra rows whose ids carry a prefix.

**Tech Stack:** Rust workspace (`p3r-ui`, `p3r-actions`, `p3r-daemon`), bash, niri KDL, Quickshell QML.

**Spec:** `docs/superpowers/specs/2026-12-22-daily-workflow-design.md`

## Global Constraints
- Only `DesktopErgonomic` changes; `P3rGame` keeps every binding.
- Zero frames while hidden or idle; no polling. Windows are read once, when search opens.
- Intel GPU only. Never run tests on the NVIDIA card.
- No `sudo`, no push. Commit steps run only after the owner allows commits.
- The working tree holds paused outline work (`hero_pass.rs`, `chara_outline.frag*`, `outline_params.rs`, `data/unknown.json`, `data/probes/`, `scripts/*outline*`): never stage or edit those files.
- Code, comments and docs in English.
- Rust tests: `P3R_NO_AUDIO=1 cargo test -p <crate> --test <file>`.

## Review Focus
1. Typing fast on Root: several letters in one event batch must all reach the search box, in order (Task 3).
2. A window closed between opening search and pressing Enter: a banner, not a crash or a silent close (Task 5).
3. `niri` not answering: search still lists apps (Task 5).
4. The direct key of screen B pressed while screen A was opened directly: `Esc` still returns to work (Task 2).
5. An unknown screen name given to the wrapper: exit 64 with usage, the daemon is not called (Task 1).

## File Structure
| File | Role |
|---|---|
| `scripts/p3r-niri-session.sh`, `session/p3r-niri.kdl` | Keys to screens |
| `shell/p3r-shell/HudBar.qml` | Date and battery open their screens |
| `crates/p3r-daemon/src/policy.rs` | Direct opens, typing on Root, routing of a chosen row |
| `crates/p3r-daemon/src/input.rs` | Letters on Root are text |
| `crates/p3r-daemon/src/search.rs` (new) | Extra search rows and what their ids mean |
| `crates/p3r-daemon/src/app.rs` | Builds the search state in one place |
| `crates/p3r-ui/src/skill.rs` | Search across everything |
| `crates/p3r-ui/src/system.rs`, `crates/p3r-actions/src/system.rs` | Shut down |

---

### Task 1: Direct keys

**Files:**
- Modify: `scripts/p3r-niri-session.sh:407` (`toggle_menu`) and its `--toggle` case
- Modify: `session/p3r-niri.kdl`, `shell/p3r-shell/HudBar.qml`
- Test: `scripts/test_m6_scripts.sh`

**Interfaces:**
- Produces: `p3r-niri-session --toggle [screen]`, which runs `p3r-daemon toggle [screen]`.

- [ ] **Step 1: Write the failing tests** in section 6 of `scripts/test_m6_scripts.sh`, with a `daemon-ok` stub that writes `$*` to `$DAEMON_LOG`:
  - `--toggle item` logs exactly `toggle item`; `--toggle` alone logs exactly `toggle`.
  - `--toggle nosuch` exits 64 and leaves the log empty.
  - In `session/p3r-niri.kdl`, each of these is on one line:

```text
Mod+Space       "--toggle" "root"
Mod+D           "--toggle" "skill"
Mod+S           "--toggle" "equip"
Mod+Shift+V     "--toggle" "item"
Mod+Alt+S       "--toggle" "config"
Mod+Escape      "--lock"
Mod+Alt+V       switch-focus-between-floating-and-tiling
Mod+Shift+H     move-column-left
Mod+Shift+L     move-column-right
```

- [ ] **Step 2: Run** `bash scripts/test_m6_scripts.sh`. Expected: the new lines print `FAIL`.
- [ ] **Step 3: Implement.** `toggle_menu [screen]` checks the name against the list in `docs/keybindings.md` section 4 before calling the daemon. In the KDL, the old `Mod+Shift+V` and `Mod+Shift+L` bindings are replaced as listed; `XF86MenuKB` becomes `root`. In `HudBar.qml` the CAMP button passes `root`, and new `MouseArea`s on the date badge and battery pill run `[sessionBin, "--toggle", "calendar"]` and `[sessionBin, "--toggle", "status"]`.
- [ ] **Step 4: Run** `bash scripts/test_m6_scripts.sh && niri validate -c session/p3r-niri.kdl`. Expected: no `FAIL`, config valid.
- [ ] **Step 5: Update** sections 1 and 4 of `docs/keybindings.md`; commit `feat(session): open daily screens with one key`.

### Task 2: Esc returns to work

**Files:**
- Modify: `crates/p3r-daemon/src/policy.rs`, `crates/p3r-daemon/src/app.rs:555-606`
- Test: `crates/p3r-daemon/tests/policy.rs`

**Interfaces:**
- Produces: `Controller::mark_direct(&mut self)`; private `direct: bool`, false by default, cleared by `hidden()` and `return_to_root()`.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn a_direct_open_goes_back_to_work_not_to_root() {
    let t = Instant::now();
    let skill = || p3r_ui::SkillState::new(vec![], 8);
    let mut c = Controller::default();
    c.shown();
    c.mark_direct();
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide);

    // Switching directly to another screen keeps the way back.
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::System)), Action::OpenSystem);
    c.open_system(t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::Hide);

    // Going to Root on purpose makes it an ordinary visit again.
    assert_eq!(c.command(Command::ToggleTarget(DeepLinkTarget::Root)), Action::None);
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None);
    assert_eq!(c.screen, Screen::Root);

    c.mark_direct();
    c.hidden();
    c.shown();
    c.open_skill(skill(), t);
    assert_eq!(c.key_at(Some(Intent::Cancel), t), Action::None, "closing forgets it");
}
```

- [ ] **Step 2: Run** `cargo test -p p3r-daemon --test policy`. Expected: `mark_direct` not found.
- [ ] **Step 3: Implement** private `fn leave(&mut self) -> Action`: `Action::Hide` when `direct`, else `return_to_root()` and `Action::None`. Use it for `Back` in `key_skill`, `key_system` and `apply_camp_event`. `return_from_subscreen` returns `Action` and uses `leave` when there is no System below; its callers return that value. `app.rs` calls `ctl.mark_direct()` right after `ctl.shown()` when the target is present and not `Root`.
- [ ] **Step 4: Run** `cargo test -p p3r-daemon --test policy --test skill_flow --test system_flow`. Expected: PASS, with `escape_walks_back_one_screen_then_hides` unchanged.
- [ ] **Step 5: Commit** `feat(daemon): return to work from a directly opened screen`.

### Task 3: Type anywhere on Root

**Files:**
- Modify: `crates/p3r-daemon/src/input.rs:236`, `crates/p3r-daemon/src/policy.rs`
- Test: `crates/p3r-daemon/src/input.rs` (its tests), `crates/p3r-daemon/tests/skill_flow.rs`

**Interfaces:**
- Produces: `Intent::Text` on `Screen::Root`; private `pending_search: String` in `Controller`, consumed by `open_skill`, cleared by `hidden()` and `return_to_root()`.

- [ ] **Step 1: Write the failing tests**

```rust
// tests/skill_flow.rs
#[test]
fn letters_typed_on_root_all_reach_the_search_box() {
    let mut c = on_skill_entry();
    let t = Instant::now();
    assert_eq!(c.key_at(Some(Intent::Text("f".into())), t), Action::OpenSkill);
    assert_eq!(c.key_at(Some(Intent::Text("i".into())), t), Action::None, "opening is already asked for");
    c.open_skill(skill(), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "fi");
    c.key_at(Some(Intent::Text("r".into())), t);
    assert_eq!(c.skill.as_ref().unwrap().filter(), "fir");
}
```

  In `input.rs`, `letters_on_root_are_text_in_the_ergonomic_profile`: on Root `j`, `q` and `g` give `Intent::Text`; `1` still gives `JumpSlot(0)`, `/` gives `QuickSearch`, space gives `Confirm`; with an owner override `"down": ["j"]`, `j` gives `Down`; in `P3rGame`, `s` still gives `Down`.
- [ ] **Step 2: Run** `cargo test -p p3r-daemon letters`. Expected: both FAIL.
- [ ] **Step 3: Implement.** In `intent_for`, for Root in `DesktopErgonomic` without Ctrl or Alt, after the alias lookup and before `ergonomic_non_skill_intent`: if `printable_text` is a single alphabetic character, return it as `Text`. In `key_root`, `Text(t)` appends to `pending_search` and returns `activate_root_entry(RootEntry::Skill)` only when it was empty before. `open_skill` applies `SkillEvent::Filter` with the collected text.
- [ ] **Step 4: Change** `desktop_ergonomic_default_supports_vim_digits_slash_tabs_and_skill_ctrl_editing` for Root only: vim letters keep moving on every other menu. This is the approved behaviour change; no other assertion may change.
- [ ] **Step 5: Run** `cargo test -p p3r-daemon --lib --test skill_flow`. Expected: PASS.
- [ ] **Step 6: Amend** ADR 0004 with a dated note, and section 3 of `docs/keybindings.md`; commit `feat(daemon): search by typing on Root`.

### Task 4: Search looks everywhere

**Files:**
- Modify: `crates/p3r-ui/src/skill.rs:266` (`visible`)
- Test: `crates/p3r-ui/tests/skill.rs`

**Interfaces:**
- Produces: `SkillState::set_extras(&mut self, extras: Vec<AppRef>)`. Extras show only while a filter is set on the first tab.

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn searching_from_the_first_tab_covers_everything_once() {
    let a = |id: &str, name: &str| AppRef { id: id.into(), name: name.into() };
    let cats = vec![
        Category { name: "Recent".into(), apps: vec![a("kitty", "Kitty")] },
        Category { name: "All apps".into(), apps: vec![a("firefox", "Firefox"), a("kitty", "Kitty")] },
        Category { name: "Games".into(), apps: vec![] },
    ];
    let mut s = SkillState::new(cats, 8);
    s.set_extras(vec![a("window:7", "Fire report")]);
    let ids = |s: &SkillState| s.visible().iter().map(|x| x.id.clone()).collect::<Vec<_>>();

    assert_eq!(ids(&s), ["kitty"], "without a filter the tab is just Recent");
    s.apply(SkillEvent::Filter("kitty".into()), 0.0);
    assert_eq!(ids(&s), ["kitty"], "listed once though two tabs hold it");
    s.apply(SkillEvent::Filter("fire".into()), 0.0);
    let found = ids(&s);
    assert!(found.contains(&"firefox".into()) && found.contains(&"window:7".into()), "{found:?}");
    s.apply(SkillEvent::SelectCategory(2), 0.0);
    assert!(s.visible().is_empty(), "other tabs keep narrowing");
}
```

- [ ] **Step 2: Run** `cargo test -p p3r-ui --test skill`. Expected: `set_extras` not found.
- [ ] **Step 3: Implement.** With a filter and `cat == 0`, candidates are the apps of all tabs in order, first occurrence of each id only, then the extras; ranking stays as it is. If an older test pins filtering inside "Recent", stop and ask the owner instead of editing it.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `fix(ui): find apps outside the Recent tab`.

### Task 5: Windows and desktop pages in search

**Files:**
- Create: `crates/p3r-daemon/src/search.rs` (declare it in `lib.rs`)
- Modify: `crates/p3r-daemon/src/policy.rs` (`key_skill`, `click_skill`), `crates/p3r-daemon/src/app.rs:581,613`
- Test: `crates/p3r-daemon/tests/search.rs` (new)

**Interfaces:**
- Consumes: `SkillState::set_extras` (Task 4), `CampCommand::FocusWindow(u64)`, `read_persona(&dyn CmdRunner)`.
- Produces:

```rust
pub enum SearchTarget { App(String), Window(u64), Go(DeepLinkTarget) }
pub fn parse_id(id: &str) -> SearchTarget;               // "window:<u64>", "go:<screen>", anything else is an app
pub fn extras(windows: &[NiriWindow]) -> Vec<AppRef>;    // windows first, then PAGES
pub const PAGES: [(&str, DeepLinkTarget); 9];
```

  `PAGES` is exactly: Clipboard → `Item`, Sound and Bluetooth → `Equip`, Wi-Fi → `Commu`, System status → `Status`, Tasks → `Quest`, Calendar → `Calendar`, Settings → `Config`, Power: lock, sleep, restart, shut down → `System`, Keyboard shortcuts → `Shortcuts`. A window row is named `<title>  ·  window`, or its `app_id` when the title is empty.

- [ ] **Step 1: Write the failing tests** in `tests/search.rs`:
  - `ids_round_trip`: `window:42` gives `Window(42)`, `go:item` gives `Go(Item)`; `firefox.desktop`, `window:x` and `go:nosuch` give `App` with the whole id.
  - `extras_name_windows_and_pages`: one window plus `PAGES` gives 10 rows, the first with id `window:42` and name `Report  ·  window`; no windows gives 9 rows.
  - `choosing_a_row_does_the_right_thing`: in a `Controller` on Skill with one such row filtered and selected, Confirm gives `Action::RunCamp(CampCommand::FocusWindow(42))` for the window, `Action::OpenCamp(CampScreenKind::Item)` for `go:item`, and `Action::Launch("firefox".into())` for an app. The same three through `click_skill(SkillHit::Row(0), t)`.
  - `a_window_that_is_gone_shows_a_banner`: `finish_action(Err("no such window".into()), true, t)` gives `Action::None` and `banner(t)` is `Some`.
- [ ] **Step 2: Run** `cargo test -p p3r-daemon --test search`. Expected: module `search` not found.
- [ ] **Step 3: Implement** `search.rs`, and one private `Controller::choose(&mut self, id: String) -> Action` used by both `key_skill` and `click_skill`. In `app.rs`, one `build_skill_state(...)` replaces the two copies; it sets the extras from `read_persona(&OsRunner)`, treating an error as no windows. Confirm that `Action::RunCamp(FocusWindow)` hides the menu on success, as it does from PERSONA.
- [ ] **Step 4: Run** `cargo test -p p3r-daemon --test search --test skill_flow --test policy`. Expected: PASS.
- [ ] **Step 5: Commit** `feat(daemon): find windows and desktop pages in search`.

### Task 6: Shut down, and one place for the network

**Files:**
- Modify: `crates/p3r-actions/src/system.rs`, `crates/p3r-ui/src/system.rs:46`, `crates/p3r-daemon/src/policy.rs` (remove the `OpenNetwork` arm)
- Test: `crates/p3r-actions/tests/system_actions.rs`, `crates/p3r-ui/tests/system.rs`, `crates/p3r-daemon/tests/{system_flow,nested_system}.rs`

**Interfaces:**
- Produces: `PowerAction::ShutDown`, run as `systemctl poweroff`. `SystemEntryKind::OpenNetwork` and `SystemOutcome::OpenNetwork` no longer exist.

- [ ] **Step 1: Write the failing tests**
  - Actions: `ShutDown` runs exactly `systemctl ["poweroff"]` through the recording runner.
  - UI: the labels of `SYSTEM_ENTRIES`, in slot order, are `["SHORTCUTS", "CONFIG", "LOCK", "SLEEP", "LOG OUT", "RESTART", "SHUT DOWN"]`; confirming SHUT DOWN gives a pending confirmation with prompt `Shut down the computer?` whose choice is `Cancel`, and only a second, deliberate Confirm gives `ExecutePower(ShutDown)`.
- [ ] **Step 2: Run** `cargo test -p p3r-actions --test system_actions` and `cargo test -p p3r-ui --test system`. Expected: `ShutDown` not found.
- [ ] **Step 3: Implement.** `SystemSlot` order stays; only labels, help and kinds move. Help for SHUT DOWN: `Turn the computer off`.
- [ ] **Step 4: Update** the tests that count steps through NETWORK (`system.rs:136,162,400`, `system_flow.rs:109,200`, `nested_system.rs:125`): the row they reach stays the same, only the number of steps changes.
- [ ] **Step 5: Run** `cargo test -p p3r-actions -p p3r-ui` and `cargo test -p p3r-daemon --test system_flow`. Expected: PASS.
- [ ] **Step 6: Commit** `feat(system): add shut down and drop the duplicate network entry`.

### Task 7: Try it as a person would

**Files:** Modify `docs/keybindings.md`, `docs/SHOWCASE.md` if a picture changed.

- [ ] **Step 1: Run** the workspace tests: `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace`. Expected: 0 failed.
- [ ] **Step 2: Run** `scripts/in-nested-niri.sh` with the daemon suite. Expected: 0 failed.
- [ ] **Step 3: Look** at a nested session (`scripts/preview-desktop.sh --capture-dir out`): search showing an app, a window and a page together; SYSTEM with SHUT DOWN uncut in its slot; the confirmation.
- [ ] **Step 4: Measure** `scripts/measure-daemon.sh 10`. Expected: 0 frames while idle, 0 NVIDIA descriptors. Compare the time to open search before and after Task 5; report it if it grew by more than 50 ms.
- [ ] **Step 5: Hand over** the `sudo scripts/install-session.sh` line and the list of changed keys. The owner tries it for a few days before phase 2 is planned.
