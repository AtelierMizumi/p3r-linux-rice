# Milestone 9 Report — Ergonomic Navigation, Fuzzy Search, Wayland Pointer & IPC Deep-Links

## 1. Overview
Milestone 9 (M9) implements [ADR 0004](file:///home/thuanc177/Projects/Apps/p3r-desktop-fresh/docs/adr/0004-ergonomic-navigation-and-pointer.md) across `p3r-ui` and `p3r-daemon` so the desktop shell works smoothly for keyboard-driven workflows, mouse/touchpad users, and compositor IPC shortcuts:
- **Dual Navigation Profiles (`DesktopErgonomic` default + `P3rGame`):** Single-key vim/desktop ergonomics (`j`/`k`/`h`/`l`, `q`, `1-9` instant slot jump, `/` quick search, `g`/`G`, `Tab`/`Shift+Tab`, `Home`/`End`/`PageUp`/`PageDown`, `Ctrl+J/K/N/P/U/W` in `SKILL`) alongside strict `DefaultInput.ini` bindings (`P3rGame`) selectable in `keybindings.json`.
- **Fuzzy Search Ranking & Word Editing:** Tiered UTF-8-safe `fuzzy_score(candidate, query)` and `delete_last_word` in `p3r-ui::skill`.
- **IPC Deep-Links & CLI Targets:** `p3r-daemon show|toggle [root|skill|system|config|audio|display|network|power|input|shortcuts]` over Unix domain socket (`Command::ShowTarget`, `Command::ToggleTarget`).
- **Native Wayland Pointer (`wl_pointer`):** Coalesced motion hover, left-click selection/activation, right-click back/hide, and vertical scroll wheel/trackpad accumulation mapped onto rotated 1920x1080 canvas coordinates, with zero idle wakeups.

## 2. Implemented Changes

### 2.1 UI Interaction, Fuzzy Matching & HUD Copy (`crates/p3r-ui`)
- `crates/p3r-ui/src/skill.rs`, `lib.rs`, `tests/skill.rs`:
  - Added `fuzzy_score(candidate, query)` ranking `Exact (10_000)` > `Prefix (5_000, tie-preserving original order)` > `Word-boundary substring / full-word acronym (3_000)` > `Mid-word substring (2_000)` > `Subsequence (1_000+)`.
  - Added UTF-8-safe `delete_last_word(s)` and extended `SkillEvent` with `ClearFilter`, `DeleteWord`, `PageUp`, `PageDown`, `First`, `Last`, `SelectIndex`, `SelectCategory`.
  - Exposed `pub mod layout` for canvas hit-testing and updated the `SKILL` bottom help bar copy.
- `crates/p3r-ui/src/system.rs`: Added `SystemEvent::{SelectIndex, SetConfirmChoice}`.
- `crates/p3r-ui/src/config.rs`: Added `ConfigEvent::SelectGroup`, exposed `MEASURED_ROWS`, `ROW_STEP_Y`, `SEL_BAR_X`, `SEL_BAR_W`, and expanded `SHORTCUT_BINDINGS` to 8 rows covering ergonomic nav, `Ctrl+J/K/N/P/W/U`, pointer controls, and IPC deep-links.
- `crates/p3r-ui/src/root.rs`: Updated Root bottom controls text to `"j/k · 1-9 · / Search · Enter · Esc"`.

### 2.2 Navigation Profiles & Keyboard Input (`crates/p3r-daemon/src/input.rs`, `policy.rs`, `docs/keybindings.md`)
- Added `NavigationProfile::{DesktopErgonomic [default], P3rGame}` (`#[serde(rename_all = "snake_case")]`, aliases `"ergonomic"` / `"desktop"`, `"game"` / `"p3r"`) and `profile: Option<NavigationProfile>` on `AliasOverrides`.
- Added `Intent::{NextTab, PrevTab, QuickSearch, JumpSlot(usize), ClearFilter, DeleteWord, PageUp, PageDown, First, Last}` routed through pure `Controller` handling across `Root`, `Skill`, `System`, `Config`, and `Shortcuts`.
- Documented both profiles, pointer interactions, and IPC CLI commands in [docs/keybindings.md](file:///home/thuanc177/Projects/Apps/p3r-desktop-fresh/docs/keybindings.md).

### 2.3 IPC Deep-Links & CLI (`crates/p3r-daemon/src/{ipc.rs,main.rs,policy.rs,app.rs}`, `tests/{ipc.rs,policy.rs}`)
- Added `DeepLinkTarget::{Root, Skill, System, Config, Audio, Display, Network, Power, Input, Shortcuts}`, `Command::{ShowTarget, ToggleTarget}`, and `Action::ShowTarget`.
- Updated `p3r-daemon` CLI to accept `show [TARGET]` and `toggle [TARGET]`, wired to `Controller::{matches_target, action_for_target, activate_root_entry}` and immediate target opening in `app.rs`.

### 2.4 Wayland Pointer & Rotated Canvas Hit-Testing (`crates/p3r-daemon/src/{pointer.rs,surface.rs,policy.rs,app.rs,lib.rs}`)
- Created `crates/p3r-daemon/src/pointer.rs` with `PointerInput`, `SkillHit`, `SystemHit`, `ConfigHit`, `surface_to_canvas`, rotated `hit_test_root`, `hit_test_skill`, `hit_test_system`, and `hit_test_config` (4 unit tests).
- Implemented `smithay_client_toolkit::seat::pointer::PointerHandler` in `crates/p3r-daemon/src/surface.rs` handling `Capability::Pointer`, coalesced motion events, `BTN_LEFT`/`BTN_RIGHT`, and vertical axis scroll accumulation (`value120` / `discrete` / `absolute`).
- Added pure `Controller` pointer methods (`hover_root`, `click_root`, `hover_skill`, `click_skill`, `hover_system`, `click_system`, `hover_config`, `click_config`, `scroll_active`) in `policy.rs` and wired `wl.take_pointer_events()` into `app.rs` with a single-frame click-action batch guard so rapid pointer events in one Wayland batch cannot double-trigger transitions or launches.

## 3. Verification Results
- **Shader build:** `bash scripts/build-ui-shaders.sh`: exit `0`.
- **Workspace release test suite (post-final edit):**
  `P3R_NO_AUDIO=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace -- --quiet`
  → **`515` passed across `51` test suites, `0` failed, `0` ignored, `0` warnings**.
- **Release daemon binary build (post-final edit):** `cargo build --release -p p3r-daemon` → exit `0`, `0` warnings.
- **Offscreen render inspection:** `P3R_NO_AUDIO=1 cargo run --release --example preview_offscreen -p p3r-daemon -- out` + inspected `out/m8-root-skill.png` and `out/m7-skill.png` via `read_file` confirming crisp bottom hint copy with zero overlap or clipping.
- **Nested Niri idle / GPU / NVIDIA isolation check (`wl_pointer` bound):**
  `bash scripts/measure-daemon.sh 10` → `frames_before_window = 100`, `frames_presented_delta = 0`, `cpu_ticks_delta = 0`, `drm_engine_render_ns_delta = 0`, `nvidia_device_fds = 0`.
- **Live nested Niri IPC deep-link smoke test:**
  - `p3r-daemon show skill` → `{"visible":true,"screen":"skill","frames_presented":18}`
  - `p3r-daemon toggle audio` (open) → `{"visible":true,"screen":"config","config_group":"Audio"}`
  - `p3r-daemon toggle audio` (close) → `{"visible":false,"screen":"root"}`, `nvidia_fds = 0`.
- **Code audit:** Automated `deep-thinker` subagent hit external `429 RESOURCE_EXHAUSTED` quota, so a complete manual diff audit was executed across all modified M9 files, catching and fixing the single-frame pointer click-action batch guard in `crates/p3r-daemon/src/app.rs`.
