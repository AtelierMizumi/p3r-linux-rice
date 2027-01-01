# M6 Session and Polish Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Deliver a daily-drivable, isolated `p3r-niri` Wayland session with `DefaultInput.ini` bindings plus an owner-editable PC alias layer, non-blocking PipeWire UI audio cues from the game's extracted audio cues, keyboard repeat, HiDPI (`buffer_scale`) & focused multi-output selection, `fcitx5` IME (`zwp_text_input_v3`) for Skill search, crash-restart supervision with a minimal text-menu fallback, owner-run SDDM session install/uninstall scripts, and complete session/keybinding/hardware-verification docs.

**Architecture:**
- **`p3r-data`** gains `input_config` (Unreal `DefaultInput.ini` `+ActionMappings` parser + JSON `Pack` resource loading) and `audio` (cue index validating all 8 game UI WAVs in the pack). `scripts/build-root-recipe.py` packs `DefaultInput.ini` and the 8 WAV cues (`pack-dev.before-m6` backup first).
- **`p3r-daemon`** replaces the temporary M3 key set (`input.m3_temporary_keys`) with `KeyMap` combining `DefaultInput.ini` + `${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/keybindings.json` (context-aware so printable game keys still type into Skill search), adds `audio::CuePlayer` (detached `pw-play` with stripped daemon env, `NullPlayer`, `FakePlayer` for tests), adds pure `KeyRepeat`, HiDPI physical swapchain scaling + `wl_surface.set_buffer_scale`, focused output lookup via `niri msg --json focused-output`, optional `zwp_text_input_v3` IME composition rendered live in `p3r-ui::skill` (`Filter: ...[preedit]`), atomic socket creation permissions in `ipc.rs`, and a `p3r-daemon fallback` UI/TTY recovery path.
- **`session/` + `scripts/` + `docs/`** provide isolated `session/p3r-niri.desktop` and `session/p3r-niri.kdl`, crash-restarting `scripts/p3r-niri-session.sh`, owner-run `scripts/install-session.sh` / `scripts/uninstall-session.sh` (tested via `--dry-run` and temp `--prefix` without `sudo`), `scripts/check-nvidia-suspend.sh`, `scripts/install-assets.sh` array quoting fix, and `docs/{install-session,keybindings}.md`.

**Tech Stack:** Rust (`p3r-data`, `p3r-ui`, `p3r-actions`, `p3r-render`, `p3r-daemon`); existing `wayland-client`, `smithay-client-toolkit`, `wayland-protocols-misc` (`zwp_text_input_v3`, already in `Cargo.lock` — promote from `[dev-dependencies]` to `[dependencies]`), `serde_json`; PipeWire CLI `/usr/bin/pw-play`; `fcitx5` + `zwp_virtual_keyboard_v1`; Bash (`whiptail`/TTY fallback) & Python 3 (`scripts/build-root-recipe.py`).

**Spec:** `docs/superpowers/specs/2026-11-28-p3r-desktop-design.md` (sections 4.4, 4.5, 7 M6, 8, 10, 12), `docs/reports/m5-system-config.md`, `data/unknown.json`, `ASSET-GUIDE.md`, `ACCESS-POLICY.md`.

---

## Global Constraints

- **Clean-room (`ACCESS-POLICY.md`):** Never read, search, or cite `~/Projects/Apps/p3r-linux-rice-legacy/`, `/mnt/Baracuda/Archives/p3r-legacy-quarantine/`, `~/Projects/_workspace/`, `legacy-gemini`, or `P3R_AES_KEY`.
- **Nothing built by eye:** Key bindings come from `P3R/Config/DefaultInput.ini` plus the explicit documented PC alias layer; UI audio cues come directly from `$P3R_EXTRACT_DIR/audio/cues/` listed in `$P3R_EXTRACT_DIR/audio/manifest.json`. Any chosen desktop constant (key repeat fallback defaults, alias defaults, crash-loop threshold/backoff, preedit bracket styling) is recorded in `data/unknown.json`.
- **Zero `sudo` & host-session preservation:** Agents NEVER run `sudo`. Existing `/usr/share/wayland-sessions/plasma.desktop`, `niri.desktop`, and user `~/.config/niri` MUST remain completely untouched. SDDM installation scripts are owner-run only (`--dry-run` and temp `--prefix` tested in CI/local shell tests).
- **Intel iGPU only & clean child env:** Spawned processes (`pw-play`, launched apps, fallback terminal) strip `P3R_PACK`, `P3R_APPS_DIR`, `P3R_RECENTS`, `VK_DRIVER_FILES` (when daemon-restricted), and `P3R_DRIVER_RESTRICTED`. Zero `nvidia_device_fds`.
- **Zero host side-effects in tests:** Unit and integration tests MUST never emit real sound through host speakers (always `FakePlayer` or `P3R_NO_AUDIO=1`), never invoke real power/quit actions, and Wayland tests run ONLY inside `scripts/in-nested-niri.sh` (`P3R_REQUIRE_WAYLAND=1`).
- **TDD mandatory (`RED -> GREEN -> REFACTOR`):** Every new feature or fix begins with a failing test observed RED before minimal implementation, with no skipped/weakened assertions.
- **No repo asset blobs / git restraint:** Never commit game audio `.wav`, `.ini`, `out/` screenshots, or binaries into git. Do not commit or push without explicit owner authorization.

---

## Review Focus

1. **Skill Search Text Input vs `DefaultInput.ini` Key Collision:** In `DefaultInput.ini`, `W/A/S/D`, `SpaceBar`, `L`, `K`, `O`, `E`, `R` map to menu actions (`PM_LU/LD/LL/LR/RR/RD/RL/RU/OPTION/TOUCH`). On `Screen::Skill`, typing `"steam"`, `"alacritty"`, or `"ok"` MUST append text to the search filter and NEVER trigger Up/Down/Category/Back; those printable game keys act as navigation only on non-text screens (`Root`, `System`, `Config`, `Shortcuts`), while arrow keys / `Return` / `Escape` / `Backspace` navigate everywhere (`Task 1`).
2. **Wayland `text-input-v3` Double-Buffered `done` & Nav-Key Safety:** `zwp_text_input_v3` sends `preedit_string`, `commit_string`, and `delete_surrounding_text` as pending events that take effect ONLY on `done` (with matching serial/enablement). Committing before `done`, forgetting to `disable()` when leaving `Screen::Skill` or hiding the overlay, or dropping preedit while `filter` is empty would corrupt search or let `fcitx5` swallow Root/System navigation (`Task 4`).
3. **HiDPI Logical vs Physical Swapchain/Viewport Coordinate Mismatch:** Setting `wl_surface.set_buffer_scale(s)` (e.g. `s = 2`) makes Wayland configure sizes logical `(lw, lh)` while Vulkan swapchain extent and `ui_pass` viewport/text pixel sizes must be physical `(lw * s, lh * s)` and `SnapshotImage` covers full physical surface. Scaling one without the other crops or shrinks the UI into a corner (`Task 3`).
4. **Non-Blocking Audio & Headless/Test Isolation:** Spawning `pw-play` synchronously (`output()` / `wait()`) stalls the 60 Hz Wayland/Vulkan loop for up to 1.09s per cue, and playing directly on `Wl`/headless CI leaks daemon env or pollutes host audio. Every cue trigger MUST dispatch asynchronously with `Stdio::null()`, strip daemon env, auto-reap/detach cleanly, respect `P3R_NO_AUDIO=1` / missing `pw-play`, and be asserted via `FakePlayer` (`Task 2`).
5. **Fallback Menu Never Traps User & Installer Preserves Host Sessions:** A corrupt/missing pack or 3 rapid daemon crashes MUST surface the fallback UI (`Retry` / `Open terminal` / `Exit session`), never spin silently in a 100% CPU loop or leave an unresponsive black compositor. `install-session.sh` and `uninstall-session.sh` MUST reject overwriting foreign `.desktop` files, touch zero files outside target paths, and leave `plasma.desktop` / `niri.desktop` byte-for-byte intact (`Tasks 5, 6`).

---

## File Structure Map

### Create
- `crates/p3r-data/src/input_config.rs` — UE `DefaultInput.ini` `+ActionMappings` parser (`GameBinding`, `DefaultInputTable`) + unit tests.
- `crates/p3r-data/src/audio.rs` — `UiCue` enum (8 UI cues), pack ID mapping, RIFF WAV header sanity check (`AudioManifest`), unit tests.
- `crates/p3r-data/tests/m6_assets.rs` — Pack asset tests (`P3R_REQUIRE_ASSETS=1`) verifying real packed `DefaultInput.ini` & all 8 UI cue WAVs.
- `crates/p3r-daemon/src/audio.rs` — `CuePlayer` trait, `PwPlayPlayer`, `NullPlayer`, `FakePlayer` (`cfg(any(test, ...))`), non-blocking playback + temp cache/pipe cleanup.
- `crates/p3r-daemon/src/repeat.rs` — Pure deterministic `KeyRepeat` timer (`delay_ms`, `rate_hz`, `press`, `release`, `focus_lost`, `next_timeout`, `poll_due`) + unit tests.
- `crates/p3r-daemon/src/ime.rs` — Pure `TextInputV3State` accumulator for `zwp_text_input_v3` double-buffered `preedit_string` / `commit_string` / `delete_surrounding_text` / `done` + unit tests.
- `crates/p3r-daemon/src/fallback.rs` — Pure recovery menu logic + TTY/dialog runner (`p3r-daemon fallback --reason ...`) for missing/corrupt pack & crash loops.
- `crates/p3r-daemon/tests/nested_ime.rs` — Nested-niri `fcitx5` + `zwp_text_input_v3` integration test (clean skip with stated reason if nested `fcitx5` unavailable) & HiDPI/repeat/multi-output tests.
- `session/p3r-niri.desktop` — SDDM Wayland session entry (`Name=P3R (Niri)`, `Exec=/usr/local/bin/p3r-niri-session`, `DesktopNames=niri`).
- `session/p3r-niri.kdl` — Isolated Niri configuration (spawns `p3r-daemon` supervisor, binds overlay toggle + terminal emergency bind; never reads `~/.config/niri`).
- `scripts/p3r-niri-session.sh` — Niri launcher + daemon supervisor with bounded exponential backoff & fallback trigger (`whiptail` / TTY / `p3r-daemon fallback`).
- `scripts/install-session.sh` — Owner-run SDDM installer (`--dry-run`, `--prefix`, `--wayland-sessions-dir`, `--bin-dir`).
- `scripts/uninstall-session.sh` — Owner-run clean uninstaller preserving `plasma.desktop` / `niri.desktop` / `p3r-niri-legacy.desktop`.
- `scripts/check-nvidia-suspend.sh` — Read-only verification helper checking Intel-only selection, `nvidia_device_fds == 0`, and PCI `runtime_status`.
- `scripts/test_m6_scripts.sh` — Automated shell test suite covering `install-session.sh`, `uninstall-session.sh`, `install-assets.sh` space-safe path quoting, `p3r-niri-session.sh` crash-loop fallback with mock binaries.
- `scripts/preview-m6.sh` — Generates M6 visual proof screenshots (`HiDPI 2x`, `Skill IME preedit`, `fallback UI`).
- `docs/install-session.md` — Owner installation, SDDM three-session coexistence, NVIDIA suspend check, and uninstall guide.
- `docs/keybindings.md` — `DefaultInput.ini` bindings, desktop action mapping, and `~/.config/p3r-desktop/keybindings.json` schema.
- `docs/reports/m6-session-polish.md` — Milestone 6 completion report (verification numbers, inspected screenshots, remaining real-hardware owner checks).

### Modify
- `scripts/build-root-recipe.py`, `scripts/test_build_root_recipe.py`, `data/pack-recipe.json` — Add `P3R/Config/DefaultInput.ini` and the 8 audio cue WAV entries (`audio/cues/<file>`).
- `scripts/install-assets.sh` — Fix unquoted `$ROOT` word-splitting (`extract_cmd` / `pack_cmd` arrays) so spaces in `$ROOT` do not break extraction/packing; copy `DefaultInput.ini` & 8 cues cleanly.
- `crates/p3r-data/src/lib.rs` — Export `input_config` and `audio` modules.
- `crates/p3r-ui/src/skill.rs`, `crates/p3r-ui/tests/...` — Support optional live IME `preedit: Option<String>` on `SkillState` so `Filter: <query>[<preedit>]` renders while composing.
- `crates/p3r-daemon/Cargo.toml` — Promote `wayland-protocols-misc` from `[dev-dependencies]` to `[dependencies]`.
- `crates/p3r-daemon/src/lib.rs`, `crates/p3r-daemon/src/main.rs` — Export new modules; add `--keymap PATH` / `fallback --reason MSG` CLI handling.
- `crates/p3r-daemon/src/input.rs` — Replace fixed M3 key set with `KeyMap::load(pack_ini, user_json_opt)` and context-aware `intent_for(screen, keypress)` + JSON PC alias override.
- `crates/p3r-daemon/src/policy.rs`, `crates/p3r-daemon/src/screens.rs`, `crates/p3r-daemon/src/ipc.rs` — Emit high-level `SoundCue` hints from `Controller`, display `preedit` in Skill runs, tighten `Listener::bind` via `0o700` staging dir + `0o600` + atomic `rename`.
- `crates/p3r-daemon/src/surface.rs`, `crates/p3r-daemon/src/app.rs` — Wire `KeyRepeat`, HiDPI `buffer_scale` + physical extent, focused output selection (`choose_output_index`), `zwp_text_input_v3` lifecycle & `done` handling, and `CuePlayer` playback.
- `data/unknown.json` — Mark `input.m3_temporary_keys` resolved (`DefaultInput.ini` + JSON alias layer), update `skill.ime` and `daemon.keys_end_to_end`, and record any chosen M6 constants under `render.chosen_constants.m6`.
- `ASSET-GUIDE.md`, `README.md` — Document packed `DefaultInput.ini` + audio cues and M6 status / links.

---

### Task 1: `DefaultInput.ini` parser, owner-editable PC alias layer, and pack integration

**Files:**
- Create: `crates/p3r-data/src/input_config.rs`, `crates/p3r-data/tests/m6_assets.rs`
- Modify: `crates/p3r-data/src/lib.rs`, `crates/p3r-daemon/src/input.rs`, `crates/p3r-daemon/src/policy.rs`, `crates/p3r-daemon/src/app.rs`, `scripts/build-root-recipe.py`, `scripts/test_build_root_recipe.py`, `data/pack-recipe.json`, `data/unknown.json`

**Interfaces:**
- Produces (`p3r-data::input_config`):
  - `GameAction` enum (`Up`, `Down`, `Left`, `Right`, `Confirm`, `Cancel`, `CategoryPrev`, `CategoryNext`, `Options`, `Touch`, `PageUp`, `PageDown`)
  - `ActionMapping { action_name: String, key: String, shift: bool, ctrl: bool, alt: bool }`
  - `DefaultInputTable { mappings: Vec<ActionMapping> }` with `parse(bytes: &[u8]) -> Result<Self, UiDataError>` and `mappings_for(&self, action: &str) -> Vec<&ActionMapping>`.
- Produces (`p3r-daemon::input`):
  - `AliasOverrides` (`serde::Deserialize`, JSON schema loaded optionally from `${XDG_CONFIG_HOME:-$HOME/.config}/p3r-desktop/keybindings.json` or `$P3R_KEYBINDINGS`)
  - `KeyMap::from_pack_and_config(ini_bytes: &[u8], override_json: Option<&[u8]>) -> Result<Self, KeyMapError>`
  - `KeyMap::intent_for(&self, screen: Screen, press: &KeyPress) -> Option<Intent>` (printable text on `Screen::Skill` types into Filter rather than triggering `W/A/S/D/SpaceBar/L/K/O/E/R`; PC alias arrows/Return/Escape/Backspace navigate on all screens; modifiers checked).
- Pack entry added: `"P3R/Config/DefaultInput.ini"` (`from`: `"raw/raw/P3R/Config/DefaultInput.ini"`, `class`: `"asset"`, `source`: `"P3R/Config/DefaultInput.ini"`).

- [ ] **Step 1: Write failing parser tests in `crates/p3r-data/src/input_config.rs`**
  - `parses_p3r_action_mappings_and_modifiers`: feeds real `[/Script/Engine.InputSettings]` snippet containing `+ActionMappings=(ActionName="PM_LU",bShift=False,bCtrl=False,bAlt=False,bCmd=False,Key=W)`, `PM_RR` (`SpaceBar` and `bShift=True,Key=LeftMouseButton`), `PM_RD` (`L`), `PM_RL` (`K`), `PM_RU` (`O`), `PM_L1` (`Z`), `PM_R1` (`M`), `PM_OPTION` (`E`), `PM_TOUCH` (`R`), ignoring `+AxisConfig` and comments; verifies exact parsed `ActionMapping` list and rejects empty/non-INI input without `[/Script/Engine.InputSettings]`.
  - Run: `cargo test --release -p p3r-data input_config`
  - Expected: FAIL (`module input_config not found`).

- [ ] **Step 2: Implement `crates/p3r-data/src/input_config.rs` and export in `crates/p3r-data/src/lib.rs`**
  - Parse `+ActionMappings=(...)` lines cleanly via key=value field extraction, handling `True`/`False`, quotes around `ActionName="..."`, and `bShift`/`bCtrl`/`bAlt`/`bCmd`/`Key`.
  - Run: `cargo test --release -p p3r-data input_config`
  - Expected: PASS.

- [ ] **Step 3: Write failing `KeyMap` & Skill-search conflict tests in `crates/p3r-daemon/src/input.rs`** (covers **Review Focus #1**)
  - `default_input_maps_wasd_koel_on_root_and_system`: with parsed real `DefaultInput.ini` subset (`PM_LU=W`, `PM_LD=S`, `PM_LL=A`, `PM_LR=D`, `PM_RR=SpaceBar`, `PM_RD=L`, `PM_RL=K`, `PM_RU=O`, `PM_L1=Z`, `PM_R1=M`), asserts `intent_for(Screen::Root, w_press) == Some(Intent::Up)`, `s -> Down`, `space -> Confirm`, `l -> Cancel` (or documented Confirm/Cancel mapping — note: check game semantics where `PM_RD` (`FaceButton_Bottom`/Enter on Xbox or `O/L/K/SpaceBar`) vs PC alias `Return`/`Escape` are mapped consistently in `KeyMap` and documented cleanly), `z -> Left`, `m -> Right`!
  - `skill_screen_lets_wasd_type_into_filter_while_arrows_still_navigate`: asserts `intent_for(Screen::Skill, KeyPress { keysym: 'w', text: Some("w") }) == Some(Intent::Text("w"))`, `' '` (`SpaceBar`) -> `Some(Intent::Text(" "))`, while `XK_UP -> Some(Intent::Up)`, `XK_DOWN -> Some(Intent::Down)`, `XK_RETURN -> Some(Intent::Confirm)`, `XK_ESCAPE -> Some(Intent::Cancel)`, `XK_BACKSPACE -> Some(Intent::Backspace)`.
  - `owner_json_override_rebinds_without_code_change_and_rejects_malformed_json`: JSON override `{"confirm": ["F1"], "cancel": ["q"]}` overrides/extends PC aliases cleanly and malformed JSON returns `KeyMapError::Json(...)` surfaced visibly on startup rather than silent fallback.
  - Run: `cargo test --release -p p3r-daemon input::tests`
  - Expected: FAIL (`KeyMap` not defined).

- [ ] **Step 4: Implement `KeyMap` in `crates/p3r-daemon/src/input.rs`, wire into `policy.rs`/`app.rs`, extend `scripts/build-root-recipe.py` & `scripts/test_build_root_recipe.py`, rebuild `pack-dev` (after copying `pack-dev` -> `pack-dev.before-m6`), and add asset test in `crates/p3r-data/tests/m6_assets.rs`**
  - Resolve `input.m3_temporary_keys` in `data/unknown.json`.
  - Run: `cargo test --release -p p3r-daemon input::tests && P3R_REQUIRE_ASSETS=1 cargo test --release -p p3r-data --test m6_assets && python3 -m unittest scripts/test_build_root_recipe.py`
  - Expected: PASS.

---

### Task 2: PipeWire UI audio cues (`CuePlayer` + 8 packed WAV cues)

**Files:**
- Create: `crates/p3r-data/src/audio.rs`, `crates/p3r-daemon/src/audio.rs`
- Modify: `crates/p3r-data/src/lib.rs`, `crates/p3r-data/tests/m6_assets.rs`, `crates/p3r-daemon/src/lib.rs`, `crates/p3r-daemon/src/policy.rs`, `crates/p3r-daemon/src/app.rs`, `scripts/build-root-recipe.py`, `scripts/test_build_root_recipe.py`, `data/pack-recipe.json`

**Interfaces:**
- Produces (`p3r-data::audio`):
  - `UiCue` enum (`Cursor`, `Confirm`, `Cancel`, `CampOpen`, `CampClose`, `Page`, `Error`, `ConfigSwitch`), `UiCue::ALL: [UiCue; 8]`
  - `UiCue::pack_id(&self) -> &'static str` mapping to `audio/cues/{0000_Sys_Cursor,0001_ok_1,0002_cancel,0003_camp_open,0004_camp_close,0005_page,0008_error,0028_Sys_Configue_Switch}.wav`
  - `validate_wav_header(bytes: &[u8]) -> Result<(), UiDataError>` (checks `RIFF` + `WAVE` header, rejects truncated/corrupt bytes).
- Produces (`p3r-daemon::audio`):
  - `trait CuePlayer { fn play(&self, cue: UiCue); }`
  - `PwPlayPlayer::from_pack(pack: &Pack, runtime_dir: &Path) -> Result<Self, AppError>` (validates all 8 WAVs from pack, extracts into a `0o700` runtime subdir, spawns `pw-play` detached via double-fork or `std::thread`/reaped child handle **non-blocking**, stripping daemon env via shared `p3r_actions::runner::strip_daemon_env` or equivalent, NO `wait()` on the main loop)
  - `NullPlayer` (used when `P3R_NO_AUDIO=1` or `pw-play` missing on `PATH` — logs once and degrades silently).
- Consumes (`Controller` / `app.rs`):
  - `Controller::take_cues(&mut self) -> Vec<UiCue>` emitted on screen show (`CampOpen`), hide (`CampClose`), cursor move (`Cursor`), category/page tab (`Page`), confirm/open (`Confirm`), back/cancel (`Cancel`), Config value step/toggle (`ConfigSwitch`), and `finish_action(Err, ...)` (`Error`).

- [ ] **Step 1: Write failing tests for `p3r-data::audio` and `p3r-daemon::audio` (including Review Focus #4)**
  - In `crates/p3r-data/src/audio.rs`: `all_8_cues_have_unique_pack_ids_and_valid_riff_checker` (rejects empty/non-RIFF slice, accepts minimal 44-byte RIFF/WAVE header).
  - In `crates/p3r-daemon/src/audio.rs`:
    - `controller_emits_expected_cues_across_root_skill_system_config_and_errors` (verifies `CampOpen`, `Cursor`, `Confirm`, `Page`, `ConfigSwitch`, `Error`, `Cancel`, `CampClose` cleanly without touching host audio).
    - `pw_play_player_is_non_blocking_strips_env_and_handles_missing_binary`: runs with a temporary stub `pw-play` script that sleeps 300ms and writes env to a temp file, asserts `player.play(UiCue::Cursor)` returns in `< 25ms` (never blocks UI thread!) and strips `P3R_PACK` / `VK_DRIVER_FILES`, and asserts missing binary degrades gracefully without panicking.
  - Run: `cargo test --release -p p3r-data audio && cargo test --release -p p3r-daemon audio::tests`
  - Expected: FAIL (modules missing).

- [ ] **Step 2: Implement `crates/p3r-data/src/audio.rs` and `crates/p3r-daemon/src/audio.rs`, wire `Controller` cues + `app.rs` (`P3R_NO_AUDIO=1` override for tests)**
  - Ensure `scripts/build-root-recipe.py` packs the 8 WAV files from `$P3R_EXTRACT_DIR/audio/cues/` (check if `$P3R_EXTRACT_DIR` has them cleanly, rebuild `pack-dev` after ensuring `pack-dev.before-m6` backup exists).
  - Extend `crates/p3r-data/tests/m6_assets.rs` (`pack_has_all_8_ui_cue_wavs_with_valid_headers`).
  - Run: `P3R_REQUIRE_ASSETS=1 cargo test --release -p p3r-data && cargo test --release -p p3r-daemon`
  - Expected: PASS (zero sound emitted during test runs).

---

### Task 3: Keyboard repeat, HiDPI (`buffer_scale`), and focused multi-output selection

**Files:**
- Create: `crates/p3r-daemon/src/repeat.rs`
- Modify: `crates/p3r-daemon/src/lib.rs`, `crates/p3r-daemon/src/surface.rs`, `crates/p3r-daemon/src/screens.rs`, `crates/p3r-daemon/src/app.rs`

**Interfaces:**
- Produces (`p3r-daemon::repeat`):
  - `RepeatRate { delay_ms: u32, rate_hz: i32 }` (from `wl_keyboard::Event::RepeatInfo`, default/disabled rate `0` stops repeat)
  - `KeyRepeat` struct with `set_rate(rate_hz: i32, delay_ms: u32)`, `key_down(press: KeyPress, now: Instant)`, `key_up(keysym_or_raw: u32)`, `clear()`, `next_deadline(&self) -> Option<Instant>`, `poll_due(&mut self, now: Instant) -> Vec<KeyPress>`.
- Produces (`p3r-daemon::surface`):
  - `OutputMeta { name: Option<String>, scale_factor: i32, logical_size: Option<(i32, i32)> }`
  - `pub fn choose_output_index(focused_name: Option<&str>, outputs: &[OutputMeta]) -> Option<usize>` (matches `niri msg --json focused-output` `name` against `OutputMeta::name`, falls back to `Some(0)` if unmatched).
  - `pub fn physical_size(logical: (u32, u32), scale: i32) -> (u32, u32)` (`(logical.0 * scale.max(1) as u32, logical.1 * scale.max(1) as u32)`).
  - `Wl` methods: `scale_factor(&self) -> i32`, `physical_size(&self) -> Option<(u32, u32)>`, `take_scale_changed(&mut self) -> bool`, `next_repeat_timeout(&self, now: Instant) -> Option<Duration>`, `poll_repeats(&mut self, now: Instant) -> Vec<KeyPress>`, calling `layer.wl_surface().set_buffer_scale(scale)` before commit and on `scale_factor_changed`.

- [ ] **Step 1: Write failing unit tests** (covers **Review Focus #3** + key repeat + multi-output)
  - `repeat.rs`: `repeats_after_delay_at_configured_rate_and_stops_on_release_or_focus_loss`, `rate_zero_disables_repeat`, `multiple_keys_latest_held_key_repeats_without_stale_drift`.
  - `surface.rs`: `choose_output_index_picks_focused_output_and_falls_back_cleanly`, `physical_size_scales_logical_extent_and_clamps_non_positive_scale`.
  - `screens.rs`: `hidpi_2x_scales_viewport_and_text_specs_to_physical_pixels` (verifies `fit_viewport(physical_size((1920, 1080), 2)) == [0.0, 0.0, 3840.0, 2160.0]` and `TextSpec.px` / `max_width` / backdrop vertices all scale consistently to physical `(3840, 2160)`).
  - Run: `cargo test --release -p p3r-daemon repeat::tests && cargo test --release -p p3r-daemon surface::tests && cargo test --release -p p3r-daemon screens::tests`
  - Expected: FAIL.

- [ ] **Step 2: Implement `repeat.rs`, `choose_output_index`, `physical_size`, `wl_keyboard::RepeatInfo` dispatch, `set_buffer_scale`, and wire `app.rs` timeout/resize/present**
  - Note: in `surface.rs`, inspect `sctk` 0.21 `wl_keyboard::Event::RepeatInfo` dispatch (or SCTK `KeyboardHandler` / `Dispatch<wl_keyboard::WlKeyboard, ...>`); integrate `next_repeat_timeout` cleanly into `ctl.policy.next_wake(now).min_opt(...)` before `wl.wait(...)` so the loop wakes strictly for repeat only while a key is held (`0` wakeups when idle!).
  - Run: `cargo test --release -p p3r-daemon` and `P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'sleep 300'" -- cargo test --release -p p3r-daemon -- --test-threads=1` (add a nested-niri key-hold repeat test + HiDPI 2x test if nested niri `scale 2` output block works).
  - Expected: PASS.

---

### Task 4: `fcitx5` IME (`zwp_text_input_v3`) for Skill search (`skill.ime`)

**Files:**
- Create: `crates/p3r-daemon/src/ime.rs`, `crates/p3r-daemon/tests/nested_ime.rs`
- Modify: `crates/p3r-daemon/Cargo.toml`, `crates/p3r-daemon/src/lib.rs`, `crates/p3r-daemon/src/surface.rs`, `crates/p3r-daemon/src/policy.rs`, `crates/p3r-daemon/src/app.rs`, `crates/p3r-ui/src/skill.rs`, `crates/p3r-daemon/src/screens.rs`, `data/unknown.json`

**Interfaces:**
- Produces (`p3r-daemon::ime`):
  - `ImePending` + `ImeState` modeling `zwp_text_input_v3` double-buffered `enter`, `leave`, `preedit_string { text, cursor_begin, cursor_end }`, `commit_string(Option<String>)`, `delete_surrounding_text { before, after }`, `done(serial)`.
  - `ImeOutput { preedit: Option<String>, committed: Option<String>, delete_before: u32 }` emitted ONLY on `done`.
  - Pure sync decision `ime_should_be_active(visible: bool, focused: bool, screen: Screen) -> bool` -> `visible && focused && screen == Screen::Skill`.
- Produces (`p3r-ui::skill`):
  - `SkillState::set_preedit(&mut self, preedit: Option<String>)` and `SkillState::preedit(&self) -> Option<&str>`.
  - When `!filter.is_empty() || preedit.is_some()`, `skill_scene` renders `Filter: <filter>[<preedit>]` (omitting brackets when `preedit` is `None`).

- [ ] **Step 1: Write failing tests (covers Review Focus #2)**
  - `crates/p3r-daemon/src/ime.rs`:
    - `pending_preedit_and_commit_apply_atomically_only_on_done` (asserts `preedit_string` + `commit_string` before `done` produce nothing, then `done` returns both atomically and clears pending state).
    - `ime_enabled_only_when_visible_focused_and_on_skill_screen` (`Root`, `System`, `Config`, `Shortcuts`, hidden, unfocused -> `false`; `Skill` + visible + focused -> `true`).
    - `delete_before_cursor_removes_utf8_bytes_safely`.
  - `crates/p3r-ui/src/skill.rs`: `skill_scene_renders_live_ime_preedit_even_when_committed_filter_is_empty`.
  - Run: `cargo test --release -p p3r-ui skill && cargo test --release -p p3r-daemon ime::tests`
  - Expected: FAIL.

- [ ] **Step 2: Promote `wayland-protocols-misc` to `[dependencies]` in `crates/p3r-daemon/Cargo.toml`; implement `ime.rs`, `skill.rs` preedit support, and `zwp_text_input_manager_v3` / `zwp_text_input_v3` handling in `surface.rs` & `app.rs`**
  - Bind `ZwpTextInputManagerV3` optionally (missing global = `None`, never fail startup).
  - Guard against duplicate xkb `Text` delivery if IME already committed on the same turn / keep `Backspace` working when `preedit` is empty.
  - Set `zwp_text_input_v3.set_cursor_rectangle(...)` over the Filter box and issue `enable()`/`commit()` when entering `Screen::Skill` and `disable()`/`commit()` when leaving `Screen::Skill` or hiding.
  - Add `crates/p3r-daemon/tests/nested_ime.rs` testing real `zwp_text_input_v3` / `fcitx5` inside `scripts/in-nested-niri.sh` (starting an isolated `fcitx5` with temp `$XDG_CONFIG_HOME` / `$DBUS_SESSION_BUS_ADDRESS` if dbus-daemon exists; cleanly printing skip reason and exiting if nested compositor lacks IME/dbus support, never faking pass).
  - Update `skill.ime` in `data/unknown.json`.
  - Run: `cargo test --release -p p3r-ui -p p3r-daemon && P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'sleep 300'" -- cargo test --release -p p3r-daemon --test nested_ime -- --test-threads=1`
  - Expected: PASS.

---

### Task 5: Crash-restart supervisor, minimal text-menu fallback (`spec §10`), and Stage 0 security tightening

**Files:**
- Create: `crates/p3r-daemon/src/fallback.rs`, `scripts/p3r-niri-session.sh`
- Modify: `crates/p3r-daemon/src/ipc.rs`, `crates/p3r-daemon/src/lib.rs`, `crates/p3r-daemon/src/main.rs`, `scripts/install-assets.sh`, `data/unknown.json`

**Interfaces:**
- Produces (`p3r-daemon::fallback` + `main.rs`):
  - `FallbackChoice { Retry, Terminal, QuitSession }`
  - `p3r-daemon fallback --reason "<msg>" [--no-tty]` (renders clean boxed ANSI/text menu; launches `$TERMINAL` / `kitty` / `foot` / `alacritty`, returns exit code `10` for Retry or `0` for QuitSession, or `whiptail` dialog when called from `p3r-niri-session.sh`).
- Produces (`scripts/p3r-niri-session.sh`):
  - Crash-restart supervisor loop around `p3r-daemon run`: bounded exponential backoff (`1s`, `2s`, `4s`), detects crash loop (`>= 3` failures inside `15s`) or missing/corrupt pack exit, opens emergency fallback UI via terminal/`whiptail`/`p3r-daemon fallback` so user is NEVER stranded. Clean `exit 0` from `p3r-daemon` does not loop.
- Security fixes:
  - `crates/p3r-daemon/src/ipc.rs`: eliminate the brief permission exposure window in `Listener::bind`: create a `0o700` staging tempdir sibling via `std::os::unix::fs::DirBuilderExt::mode(0o700)`, bind the socket inside it, set `0o600` on the socket file, then `std::fs::rename` atomically into `path` (and drop staging dir).
  - `scripts/install-assets.sh`: replace unquoted `read -r -a` splitting `$ROOT` with proper bash arrays (`extract_cmd=(...)`, `pack_cmd=(...)`) supporting spaces in `$ROOT` and `--paks` / `--pack`.

- [ ] **Step 1: Write failing tests (covers Review Focus #5)**
  - `ipc.rs`: `listener_socket_is_0600_and_works_when_stale_file_removed` (verifies `mode & 0o777 == 0o600`, zero staging leftover files in `$XDG_RUNTIME_DIR`).
  - `fallback.rs`: `parses_choices_formats_reason_and_handles_missing_pack_prompt`.
  - `scripts/test_m6_scripts.sh` (shell tests):
    - `test_install_assets_handles_spaces_in_path` (temp dir containing spaces `"with spaces"`, verifying `--dry-run` / stubbed `P3R_EXTRACT_BIN` + `P3R_PACK_BIN` succeed cleanly).
    - `test_session_supervisor_backs_off_and_enters_fallback_after_crash_loop` (mock `p3r-daemon` failing 3 times quickly -> asserts backoff + fallback command invoked with error reason, never infinite loop; also tests clean exit 0 stops immediately).
  - Run: `cargo test --release -p p3r-daemon ipc::tests && cargo test --release -p p3r-daemon fallback::tests && bash scripts/test_m6_scripts.sh`
  - Expected: FAIL.

- [ ] **Step 2: Implement `fallback.rs`, `ipc.rs` atomic `0o700`/`0o600` staging bind, `scripts/install-assets.sh` quoting fix, and `scripts/p3r-niri-session.sh`**
  - Run: `cargo test --release -p p3r-daemon && bash scripts/test_m6_scripts.sh`
  - Expected: PASS.

---

### Task 6: SDDM `p3r-niri` session bundle, owner-run installer, NVIDIA check script, and docs

**Files:**
- Create: `session/p3r-niri.desktop`, `session/p3r-niri.kdl`, `scripts/install-session.sh`, `scripts/uninstall-session.sh`, `scripts/check-nvidia-suspend.sh`, `docs/install-session.md`, `docs/keybindings.md`
- Modify: `scripts/test_m6_scripts.sh`, `ASSET-GUIDE.md`, `README.md`, `data/unknown.json`

**Interfaces:**
- Produces:
  - `session/p3r-niri.desktop`: mirrors `/usr/share/wayland-sessions/niri.desktop` (`Name=P3R (Niri)`, `Comment=Persona 3 Reload–inspired niri Wayland session`, `Exec=/usr/local/bin/p3r-niri-session`, `Type=Application`, `DesktopNames=niri`).
  - `session/p3r-niri.kdl`: isolated Niri session config (binds `Mod+Space` / `XF86MenuKB` -> `spawn "p3r-daemon" "toggle"`, `Mod+T` -> terminal fallback, spawns `p3r-daemon` via supervisor, never reads `~/.config/niri`). Validate syntax with `niri validate -c session/p3r-niri.kdl` if supported!
  - `scripts/install-session.sh` & `scripts/uninstall-session.sh`: support `--dry-run`, `--bin-dir`, `--wayland-sessions-dir`, `--share-dir`; validate `niri` & built `p3r-daemon` binary; NEVER modify `plasma.desktop`, `niri.desktop`, or `p3r-niri-legacy.desktop`; verify root/writable target cleanly without embedding `sudo` inside automated tests.
  - `scripts/check-nvidia-suspend.sh`: read-only check reporting `p3r-daemon gpu`, open `/dev/nvidia*` fds (`0`), and NVIDIA PCI `/sys/bus/pci/devices/*/power/runtime_status` before/after quiet window.
  - `docs/install-session.md` and `docs/keybindings.md`: complete English docs linked from `README.md`.

- [ ] **Step 1: Add failing installer & session-isolation tests to `scripts/test_m6_scripts.sh`** (covers **Review Focus #5**)
  - `test_install_and_uninstall_preserve_existing_sessions`: populates temp `wayland-sessions/` with sentinel `plasma.desktop` and `niri.desktop` (recording SHA-256), runs `install-session.sh --bin-dir "$tmp/bin" --wayland-sessions-dir "$tmp/ws" --share-dir "$tmp/share"`, asserts `p3r-niri.desktop`, `p3r-niri-session`, and `p3r-niri.kdl` exist and `plasma.desktop`/`niri.desktop` hashes are unchanged, runs `uninstall-session.sh` with same flags, asserts `p3r-*` artifacts removed and sentinel `.desktop` files still match SHA-256 verbatim! Also validates `session/p3r-niri.kdl` with `niri validate -c` if `niri validate` exists.
  - Run: `bash scripts/test_m6_scripts.sh`
  - Expected: FAIL (`session/p3r-niri.desktop` / `install-session.sh` missing).

- [ ] **Step 2: Create `session/p3r-niri.desktop`, `session/p3r-niri.kdl`, `scripts/install-session.sh`, `scripts/uninstall-session.sh`, `scripts/check-nvidia-suspend.sh`, `docs/install-session.md`, `docs/keybindings.md`; update `ASSET-GUIDE.md` and `README.md`**
  - Verify `niri validate -c session/p3r-niri.kdl` and `bash scripts/test_m6_scripts.sh` PASS.

---

### Task 7: Visual verification, 30s idle check, independent whole-branch review + fix wave, full suite, and M6 report

**Files:**
- Create: `scripts/preview-m6.sh`, `docs/reports/m6-session-polish.md`
- External Tier-2 artifact: `~/.local/state/agent-artifacts/p3r-desktop-fresh/2026-11/ledger-m6.md`

- [ ] **Step 1: Generate and visually inspect M6 screenshots via `scripts/preview-m6.sh`**
  - Capture and inspect (`read_file` on PNGs):
    1. Offscreen HiDPI 2x (`3840x2160`) Root & Skill frames confirming crisp scaled UI/text.
    2. Offscreen / nested Skill screen with active IME preedit (`Filter: app[あい]`) showing live composition highlight without overlap/clipping.
    3. Nested-niri `System` & `Skill` frames + fallback menu output capture.
- [ ] **Step 2: Measure 30s idle policy & NVIDIA fd count after M6 wiring**
  - Run `scripts/measure-daemon.sh` (`out/m6-idle.json`): verify `frames_presented_delta == 0`, `cpu_ticks_delta == 0`, `drm_engine_render_ns_delta == 0`, `nvidia_device_fds == 0`.
- [ ] **Step 3: Independent whole-branch review (`deep-thinker`) + 1 fix wave (with TDD RED->GREEN per fix) + scoped re-review**
  - Dispatch `deep-thinker` (`Model: "pro"`) against `git diff v0.5.0` checking all Review Focus items, clean-room compliance, `sudo`/host-session safety, audio non-blocking, IME `done` buffering, and HiDPI math.
  - Fix every Blocker/Important finding with RED->GREEN tests, then re-verify.
- [ ] **Step 4: Run complete final verification suite**
  - `P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 cargo test --release --workspace`
  - `P3R_REQUIRE_WAYLAND=1 P3R_REQUIRE_GPU=1 P3R_REQUIRE_ASSETS=1 scripts/in-nested-niri.sh --client "kitty -e sh -c 'echo hi; sleep 300'" -- cargo test --release -p p3r-daemon -- --test-threads=1` (3 consecutive runs!)
  - `python3 -m unittest scripts/test_build_root_recipe.py scripts/test_audit_camp_compose.py scripts/test_audit_skill_screen.py scripts/test_audit_system_screen.py`
  - `P3R_REQUIRE_ASSETS=1 python3 scripts/check-reference-frames.py`
  - `bash scripts/test_m6_scripts.sh`
- [ ] **Step 5: Write `docs/reports/m6-session-polish.md` and `~/.local/state/agent-artifacts/p3r-desktop-fresh/2026-11/ledger-m6.md`**
  - Document every verified check, inspected screenshot summary, and explicit **Owner Hardware Checks** still requiring a real SDDM/DRM session outside nested niri:
    1. Owner runs `sudo scripts/install-session.sh` and logs into `P3R (Niri)` from SDDM while confirming `KDE Plasma` and `Niri — Mizu` still boot cleanly.
    2. Owner presses keys on real DRM output (exclusive keyboard + key repeat + real `fcitx5` Telex/Japanese composition).
    3. Owner runs `scripts/check-nvidia-suspend.sh` during quiet desktop session to confirm dGPU reaches `runtime_status = suspended`.

---

## Self-Review Checklist
- [x] Every spec §7 M6 & §10 requirement covered (`DefaultInput.ini` + PC alias layer, PipeWire cues, key repeat, HiDPI, multi-output focus, `fcitx5` IME, crash-restart + minimal fallback, SDDM `p3r-niri`, Stage 0 security fixes, docs).
- [x] Zero fake/guessed game constants; pack changes backed up (`pack-dev.before-m6`); zero `sudo` or host session mutation in agent tasks.
- [x] Each task ends in an independently testable TDD gate; Review Focus names 5 concrete failure modes pinned by explicit tests.
